//! What every dock and overlay shares: recent chat, what is on stream now, connection state and saved
//! settings. Changes are broadcast while the lock is held, so pages see them in order.

use crate::bot::{self, Cmd};
use crate::events::Signal;
use crate::media::{self, Art};
use crate::now;
use crate::store::{PLATFORMS, SCREENS, Store};
use axum::extract::ws::Utf8Bytes;
use kosmik_core::link::ObsLink;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use crate::voices::Clip;
use tokio::sync::{Notify, broadcast, mpsc, oneshot};

const HISTORY: usize = 400;
/// Votes still count this long after the timer, because viewers see the stream late.
const LATE_VOTES: i64 = 10_000;
const RESULTS: i64 = 15_000;
const SAMPLES: i64 = 5 * 60_000;
/// Air between two alerts, and how many wait at most.
const ALERT_GAP: i64 = 700;
const ALERTS: usize = 40;
/// An extra output that streamed this long is expected in the next streams too.
const KNOWN_AFTER: i64 = 60_000;
/// It is missed when it is off this long, but never in the first minutes: some are started by hand.
const MISSED_AFTER: i64 = 30_000;
const SETTLED_AFTER: i64 = 120_000;
/// Profile pictures asked for at once, how many wait and how many are remembered.
const FACES: usize = 4;
const FACES_WAITING: usize = 100;
const FACES_KNOWN: usize = 5000;

pub struct Hub {
    inner: Mutex<Inner>,
    tx: broadcast::Sender<Utf8Bytes>,
    bot: mpsc::UnboundedSender<Cmd>,
    /// Name of the Windows credential that holds the Streamer.bot password.
    pub credential: String,
    /// Fixed address for this run (development and tests).
    fixed_bot: Option<String>,
    /// The suite's connection to OBS. Without one (tests) a moment has no replay.
    pub obs: OnceLock<Arc<ObsLink>>,
    /// Lines being made or heard. Locked only for a moment, and never while waiting for the rest.
    clips: Mutex<Vec<(Value, Arc<Clip>)>>,
    speech: Notify,
    faces: Notify,
}

/// What OBS says about its stream: for how long it runs (None: it doesn't) and the extra outputs with whether each is on.
pub struct Seen {
    pub streaming: Option<i64>,
    pub extras: Vec<(String, bool)>,
}

struct Inner {
    store: Store,
    items: VecDeque<Value>,
    live: Value,
    bot: Value,
    layouts: Value,
    broadcasts: Value,
    emotes: Map<String, Value>,
    /// Lower-case ids, logins and names of the streamer's own accounts, as "Platform/name".
    own: Vec<String>,
    votes: HashMap<String, usize>,
    /// The song playing on this PC, and its cover.
    music: Value,
    art: Option<Art>,
    /// Who followed, supported or raided during this stream, for the credits.
    thanks: Vec<Value>,
    /// When the last stream ended.
    stopped: i64,
    /// The last gift of several subs: some platforms also report each of them on its own.
    gift: (String, i64),
    /// Alerts waiting for their turn, and when the next one may start.
    alerts: VecDeque<Value>,
    alert_at: i64,
    /// OBS itself said it is streaming, and whether the start time comes from there.
    on_air: bool,
    from_obs: bool,
    /// Since when each extra output is on, and since when each expected one is off.
    on_since: HashMap<String, i64>,
    off_since: HashMap<String, i64>,
    /// Lines waiting to be read aloud, and who wrote the last one.
    lines: VecDeque<Value>,
    spoke: String,
    /// Profile pictures of people on Twitch by their id, and who is still to be looked up.
    pictures: HashMap<String, String>,
    faceless: VecDeque<String>,
    /// The streamer's channel on each platform: id, login, name and picture.
    channels: Map<String, Value>,
}

/// Does any chat on stream show profile pictures?
fn shows_faces(settings: &Value) -> bool {
    let o = &settings["overlays"];
    o["chat"]["pictures"] != "" || o["copies"].as_object().into_iter().flatten().any(|(id, c)| id.starts_with("chat-") && c["set"]["pictures"] != "")
}

fn blank_live() -> Value {
    let platforms: Map<String, Value> = PLATFORMS.iter()
        .map(|p| (p.to_string(), json!({ "connected": null, "live": null, "viewers": null, "viewersAt": 0 }))).collect();
    json!({
        "platforms": platforms, "info": {}, "broadcast": "", "featured": null, "timers": {}, "poll": null,
        "chatHidden": false, "chatSince": null, "ad": null, "credits": null, "samples": null, "startedAt": null, "handled": null,
        "alert": null, "alertsWaiting": 0, "alertsPaused": false, "alertPages": 0,
        "missing": [], "quiet": [],
        "speech": { "muted": false, "paused": false, "waiting": 0, "making": null, "now": null, "error": null, "pages": 0, "compat": null },
        "announce": { "hook": null, "due": null, "posted": false, "at": null, "error": null, "test": false, "busy": false }
    })
}

pub type Reply = Result<Value, (u16, &'static str)>;

impl Hub {
    pub fn new(store: Store, credential: String, fixed_bot: Option<String>) -> (Arc<Hub>, mpsc::UnboundedReceiver<Cmd>) {
        let (bot, rx) = mpsc::unbounded_channel();
        let inner = Inner {
            store, items: VecDeque::new(), live: blank_live(), broadcasts: json!([]), emotes: Map::new(), own: vec![], votes: HashMap::new(), music: Value::Null, art: None, thanks: vec![], stopped: 0, gift: (String::new(), 0), alerts: VecDeque::new(), alert_at: 0,
            on_air: false, from_obs: false, on_since: HashMap::new(), off_since: HashMap::new(), lines: VecDeque::new(), spoke: String::new(), pictures: HashMap::new(), faceless: VecDeque::new(), channels: Map::new(),
            bot: json!({ "state": "connecting", "version": null, "action": "unknown", "actionVersion": 0, "latest": bot::ACTION_VERSION }),
            layouts: json!({ "online": false, "profiles": [], "active": null, "wanted": null, "locked": false, "since": 0 }),
        };
        let (tx, _) = broadcast::channel(512);
        (Arc::new(Hub { inner: Mutex::new(inner), tx, bot, credential, fixed_bot, obs: OnceLock::new(), clips: Mutex::new(vec![]), speech: Notify::new(), faces: Notify::new() }), rx)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Callers hold the lock: that keeps the order pages see.
    fn emit(&self, _held: &Inner, message: Value) {
        let _ = self.tx.send(message.to_string().into());
    }
    fn emit_live(&self, s: &Inner) {
        self.emit(s, json!({ "t": "live", "live": s.live }));
    }
    fn emit_bot(&self, s: &Inner) {
        self.emit(s, json!({ "t": "bot", "bot": s.bot }));
    }

    /// The full state and every change after it, with nothing lost in between.
    pub fn join(&self) -> (Utf8Bytes, broadcast::Receiver<Utf8Bytes>) {
        let s = self.lock();
        let hello = json!({
            "t": "hello", "build": crate::BUILD.as_str(), "version": crate::VERSION, "now": now(), "settings": s.store.data, "live": s.live,
            "bot": s.bot, "layouts": s.layouts, "broadcasts": s.broadcasts, "emotes": s.emotes, "items": s.items, "music": s.music,
            "hasPassword": crate::secrets::read(&self.credential).is_some()
        });
        (hello.to_string().into(), self.tx.subscribe())
    }

    pub fn health(&self) -> Value {
        let s = self.lock();
        json!({ "app": "kosmik-control", "version": crate::VERSION, "streamerbot": s.bot["state"], "action": s.bot["action"] })
    }
    pub fn status(&self) -> String {
        self.lock().bot["state"].as_str().unwrap_or("").to_string()
    }

    // ---------- settings ----------

    pub fn patch(&self, patch: &Value) -> Reply {
        let mut s = self.lock();
        let (address, faces) = (s.store.data["bot"].clone(), shows_faces(&s.store.data));
        s.store.patch(patch).map_err(|e| {
            crate::log::line(format!("couldn't save control.json: {e}"));
            (500, "not_saved")
        })?;
        self.emit(&s, json!({ "t": "settings", "settings": s.store.data }));
        if s.store.data["bot"] != address {
            let _ = self.bot.send(Cmd::Reconnect);
        }
        if !faces && shows_faces(&s.store.data) {
            // What is on screen now gets its pictures too.
            let recent: Vec<String> = s.items.iter().rev().filter(|i| i["source"] == "Twitch" && i["picture"] == "").take(50).filter_map(|i| i["userId"].as_str().map(String::from)).collect();
            for id in recent {
                self.want_face(&mut s, &id);
            }
        }
        Ok(json!({ "ok": true }))
    }

    pub fn bot_url(&self) -> String {
        if let Some(url) = &self.fixed_bot {
            return url.clone();
        }
        let s = self.lock();
        let b = &s.store.data["bot"];
        format!("ws://{}:{}/", b["host"].as_str().unwrap_or("127.0.0.1"), b["port"])
    }

    pub fn password(&self, password: Option<&str>) -> Reply {
        match password {
            Some(p) if !p.is_empty() && p.len() <= 500 => {
                if !crate::secrets::write(&self.credential, p) {
                    return Err((500, "not_saved"));
                }
            }
            Some(_) => return Err((400, "invalid")),
            None => crate::secrets::forget(&self.credential),
        }
        let s = self.lock();
        self.emit(&s, json!({ "t": "password", "saved": password.is_some() }));
        let _ = self.bot.send(Cmd::Reconnect);
        Ok(json!({ "ok": true }))
    }
    pub fn refresh(&self) {
        let _ = self.bot.send(Cmd::Refresh);
    }

    // ---------- Streamer.bot ----------

    pub fn bot_info(&self, info: &Value) {
        let mut s = self.lock();
        s.bot["version"] = info["version"].clone();
    }
    pub fn bot_online(&self, sources: Vec<String>) {
        let mut s = self.lock();
        s.bot["state"] = json!("online");
        s.bot["sources"] = json!(sources);
        self.emit_bot(&s);
    }
    pub fn bot_lost(&self, state: &str) {
        let mut s = self.lock();
        if s.bot["state"] == state {
            return;
        }
        s.bot["state"] = json!(state);
        s.bot["action"] = json!("unknown");
        s.bot["actionVersion"] = json!(0);
        // Nothing is known about the platforms without Streamer.bot: old numbers would look current.
        for p in PLATFORMS {
            s.live["platforms"][p] = json!({ "connected": null, "live": null, "viewers": null, "viewersAt": 0 });
        }
        self.emit_bot(&s);
        self.emit_live(&s);
    }
    pub fn action_missing(&self, state: &str) {
        let mut s = self.lock();
        if s.bot["action"] != state {
            s.bot["action"] = json!(state);
            s.bot["actionVersion"] = json!(0);
            self.emit_bot(&s);
        }
    }
    pub fn action_ready(self: &Arc<Self>, version: i64, streaming: Option<bool>) {
        let mut s = self.lock();
        // OBS itself knows better: Streamer.bot says "no" too when it isn't connected to OBS.
        if streaming == Some(false) && !s.on_air && !s.live["startedAt"].is_null() {
            s.live["startedAt"] = Value::Null;
            self.emit_live(&s);
        }
        if s.bot["action"] == "ready" && s.bot["actionVersion"] == version {
            return;
        }
        s.bot["action"] = json!("ready");
        s.bot["actionVersion"] = json!(version);
        self.emit_bot(&s);
        drop(s);
        self.faces.notify_one();
        // Fill "on the channels now" so the docks can compare without a click.
        for p in ["Twitch", "YouTube"] {
            let hub = self.clone();
            tokio::spawn(async move { hub.read_info(p).await });
        }
    }

    pub fn accounts(&self, packet: &Value) {
        let mut s = self.lock();
        s.own.clear();
        for p in PLATFORMS {
            let account = &packet["platforms"][p.to_lowercase()];
            if account.is_object() {
                let first = |keys: &[&str]| keys.iter().find_map(|k| account[*k].as_str().filter(|v| !v.is_empty())).unwrap_or("").to_string();
                let (login, name) = (first(&["broadcastUser", "broadcastUserLogin", "broadcasterLogin", "broadcastLogin"]), first(&["broadcastUserName", "broadcasterUserName"]));
                let c = s.channels.entry(p).or_insert_with(|| json!({ "picture": "" }));
                c["id"] = json!(first(&["broadcastUserId", "broadcasterUserId"]));
                c["login"] = json!(if login.is_empty() { name.to_lowercase() } else { login });
                c["name"] = json!(name);
                let picture = first(&["broadcastUserProfileImage", "broadcasterProfileUrl", "broadcastUserProfilePicture"]);
                if !picture.is_empty() {
                    c["picture"] = json!(picture);
                }
            }
            for (k, v) in account.as_object().into_iter().flatten() {
                if k.starts_with("broadcast") && ["Id", "Login", "Name", "User"].iter().any(|end| k.ends_with(end)) {
                    let text = v.as_str().map(str::to_lowercase).unwrap_or_else(|| v.to_string());
                    s.own.push(format!("{p}/{text}"));
                }
            }
            let listed = |k: &str| packet[k].as_array().is_some_and(|l| l.iter().any(|x| x.as_str().is_some_and(|x| x.eq_ignore_ascii_case(p))));
            let connected = if listed("connected") { json!(true) } else if listed("disconnected") { json!(false) } else { Value::Null };
            // This snapshot can lag behind a chat-disconnected event, so it never turns one back on by itself
            // unless the state was unknown; the matching "connected" event or a message does that.
            if s.live["platforms"][p]["connected"].is_null() || connected == false {
                s.live["platforms"][p]["connected"] = connected;
            }
        }
        self.emit_live(&s);
    }
    pub fn emotes(&self, source: &str, sets: &Value) {
        let mut s = self.lock();
        s.emotes.insert(source.into(), sets.clone());
        self.emit(&s, json!({ "t": "emotes", "source": source, "sets": sets }));
    }
    pub fn broadcasts(self: &Arc<Self>, list: &Value) {
        let mut s = self.lock();
        let usable: Vec<Value> = list.as_array().into_iter().flatten()
            .filter(|b| b["id"].is_string() && !["complete", "revoked"].contains(&b["status"].as_str().unwrap_or("")))
            .map(|b| json!({ "id": b["id"], "title": b["title"], "privacy": b["privacy"], "status": b["status"], "start": b["scheduledStartTime"] }))
            .collect();
        let chosen = s.live["broadcast"].as_str().unwrap_or("").to_string();
        let still = usable.iter().any(|b| b["id"] == chosen.as_str());
        // One broadcast needs no choice. With several, the streamer picks.
        let next = if still { chosen.clone() } else if usable.len() == 1 { usable[0]["id"].as_str().unwrap_or("").into() } else { String::new() };
        if s.broadcasts != json!(usable) {
            s.broadcasts = json!(usable);
            self.emit(&s, json!({ "t": "broadcasts", "broadcasts": s.broadcasts }));
        }
        if next != chosen {
            s.live["broadcast"] = json!(next);
            s.live["info"]["YouTube"] = Value::Null;
            self.emit_live(&s);
            drop(s);
            let hub = self.clone();
            tokio::spawn(async move { hub.read_info("YouTube").await });
        }
    }
    pub fn choose_broadcast(self: &Arc<Self>, id: &str) -> Reply {
        let mut s = self.lock();
        if !id.is_empty() && !s.broadcasts.as_array().is_some_and(|l| l.iter().any(|b| b["id"] == id)) {
            return Err((404, "gone"));
        }
        s.live["broadcast"] = json!(id);
        s.live["info"]["YouTube"] = Value::Null;
        self.emit_live(&s);
        drop(s);
        let hub = self.clone();
        tokio::spawn(async move { hub.read_info("YouTube").await });
        Ok(json!({ "ok": true }))
    }

    /// Runs our Streamer.bot action, after any that are already waiting. Never retried: a lost reply doesn't
    /// mean nothing happened.
    pub async fn action(&self, payload: Value) -> Value {
        let (reply, answer) = oneshot::channel();
        if self.bot.send(Cmd::Action { payload, reply }).is_err() {
            return json!({ "error": "disconnected" });
        }
        match tokio::time::timeout(Duration::from_secs(40), answer).await {
            Ok(Ok(v)) => v,
            Ok(Err(_)) => json!({ "error": "disconnected" }),
            Err(_) => json!({ "error": "no_reply" }),
        }
    }

    fn info(&self, source: &str, found: &Value) {
        let mut s = self.lock();
        let mut next = json!({ "title": found["title"], "category": found["category"] });
        if let Some(art) = found["art"].as_str() {
            next["art"] = json!(art);
        }
        if let Some(picture) = found["picture"].as_str().filter(|p| p.starts_with("https://")) {
            s.channels.entry(source).or_insert_with(|| json!({}))["picture"] = json!(picture);
        }
        if s.live["info"][source] != next {
            s.live["info"][source] = next;
            self.emit_live(&s);
        }
    }
    async fn read_info(&self, platform: &str) {
        let broadcast = self.lock().live["broadcast"].as_str().unwrap_or("").to_string();
        if platform == "YouTube" && broadcast.is_empty() {
            return;
        }
        self.metadata(&json!({ "operation": "read", "platform": platform, "broadcast": broadcast })).await;
    }
    pub async fn metadata(&self, request: &Value) -> Value {
        let mut payload = Map::new();
        for k in ["operation", "platform", "broadcast", "account", "beforeTitle", "beforeCategory", "title", "category"] {
            if !request[k].is_null() {
                payload.insert(k.into(), request[k].clone());
            }
        }
        let found = self.action(Value::Object(payload)).await;
        let platform = request["platform"].as_str().unwrap_or("");
        if request["operation"] == "read" && found["error"].is_null() && platform != "Kick" {
            self.info(platform, &found);
        }
        // Kick can't be read back, so remember what it accepted.
        if request["operation"] == "apply" && platform == "Kick" {
            let mut known = self.lock().live["info"]["Kick"].clone();
            for k in ["title", "category"] {
                if found[format!("{k}Accepted")] == true {
                    known[k] = request[k].clone();
                }
            }
            if known.is_object() {
                self.info("Kick", &known);
            }
        }
        found
    }

    // ---------- chat ----------

    pub fn signal(&self, signal: Signal) {
        let mut s = self.lock();
        match signal {
            Signal::Item(item) => self.receive(&mut s, item),
            Signal::Delete(key) => self.remove(&mut s, "deleted", |i| i["key"] == key.as_str()),
            Signal::Purge { source, id, login } => self.purge(&mut s, &source, &id, &login),
            Signal::Clear(source) => self.remove(&mut s, "cleared", |i| i["kind"] == "chat" && i["source"] == source.as_str()),
            Signal::Platform(source, patch) => {
                let mut changed = false;
                for (k, v) in patch.as_object().into_iter().flatten() {
                    changed |= s.live["platforms"][&source][k] != *v;
                    s.live["platforms"][&source][k] = v.clone();
                }
                if changed {
                    self.emit_live(&s);
                }
            }
            Signal::Info(source, info) => {
                s.live["info"][&source] = info;
                self.emit_live(&s);
            }
            Signal::Streaming(on) => {
                // Back after a crash or a short cut: still the same stream for the credits.
                if on && s.live["startedAt"].is_null() && now() - s.stopped > 15 * 60_000 {
                    s.thanks.clear();
                    if s.store.data["overlays"]["goal"]["fresh"] == true {
                        self.keep(&mut s, &json!({ "overlays": { "goal": { "follow": { "value": 0 }, "sub": { "value": 0 }, "custom": { "value": 0 } } } }));
                    }
                }
                s.from_obs = false;
                if on { s.live["startedAt"] = json!(now()) } else { ended(&mut s, now()) }
                s.live["samples"] = Value::Null;
                self.emit_live(&s);
            }
            Signal::Ad(seconds) => {
                s.live["ad"] = json!({ "until": now() + seconds.clamp(0, 600) * 1000 });
                self.emit_live(&s);
            }
            Signal::Broadcasts => {}
        }
    }

    fn receive(&self, s: &mut Inner, mut item: Value) {
        let key = item["key"].clone();
        if s.items.iter().any(|i| i["key"] == key) {
            return;
        }
        let source = item["source"].as_str().unwrap_or("").to_string();
        if source == "Twitch" && item["picture"] == "" && item["anonymous"] != true {
            let id = item["userId"].as_str().unwrap_or("").to_string();
            match s.pictures.get(&id) {
                Some(known) => item["picture"] = json!(known),
                None if shows_faces(&s.store.data) => self.want_face(s, &id),
                None => {}
            }
        }
        if item["kind"] == "chat" {
            let named = |k: &str| s.own.contains(&format!("{source}/{}", item[k].as_str().unwrap_or("?").to_lowercase()));
            let own = item["owner"] == true || named("userId") || named("login");
            item["own"] = json!(own);
            if own && item["picture"] != "" && !source.is_empty() {
                s.channels.entry(source.clone()).or_insert_with(|| json!({}))["picture"] = item["picture"].clone();
            }
            if own {
                // The same words sent to three chats come back three times: show one row with three badges.
                let since = now() - 15_000;
                let twin = s.items.iter().rposition(|i| {
                    i["own"] == true && i["text"] == item["text"] && i["at"].as_i64() >= Some(since) && i["source"] != item["source"]
                        && !i["also"].as_array().is_some_and(|a| a.contains(&item["source"]))
                });
                if let Some(at) = twin {
                    let twin = &mut s.items[at];
                    match twin["also"].as_array_mut() {
                        Some(also) => also.push(item["source"].clone()),
                        None => twin["also"] = json!([item["source"]]),
                    }
                    let row = twin.clone();
                    self.emit(s, json!({ "t": "item", "item": row }));
                    return;
                }
            }
            // "@channel" on any platform asks for the streamer.
            let mentioned = !own && item["text"].as_str().unwrap_or("").to_lowercase().split_whitespace()
                .filter_map(|w| w.strip_prefix('@')).map(|w| w.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_'))
                .any(|w| s.own.iter().any(|o| o.split_once('/').is_some_and(|(_, name)| name == w)));
            if mentioned {
                item["highlight"] = json!(true);
            }
            if item["test"] != true && vote(s, &item) {
                item["vote"] = json!(true);
            }
            if PLATFORMS.contains(&source.as_str()) && s.live["platforms"][&source]["connected"] != true && item["test"] != true {
                s.live["platforms"][&source]["connected"] = json!(true);
                self.emit_live(s);
            }
        }
        let mut part_of_gift = false;
        if item["kind"] == "event" && item["type"] == "gift" {
            let giver = format!("{source}/{}", item["author"].as_str().unwrap_or(""));
            let t = now();
            if item["count"].as_i64().unwrap_or(1) > 1 {
                s.gift = (giver, t);
            } else {
                part_of_gift = s.gift.0 == giver && t - s.gift.1 < 20_000;
            }
        }
        // Anonymous gifts still fill the goal; nobody is named.
        if item["kind"] == "event" && item["test"] != true && item["anonymous"] == true && !part_of_gift {
            self.count_event(s, &item);
        }
        if item["kind"] == "event" && item["test"] != true && item["anonymous"] != true && item["author"] != "" && item["type"] != "reward" {
            let group = match item["type"].as_str() { Some("raid") => "raid", Some("follow" | "subscriber") => "follow", _ => "support" };
            let entry = json!({ "group": group, "source": source, "author": item["author"], "userId": item["userId"], "login": item["login"] });
            let known = s.thanks.iter().any(|t| t["group"] == group && t["source"] == entry["source"] && t["author"] == entry["author"]);
            if s.thanks.len() < 1000 && !known {
                s.thanks.push(entry);
            }
            // Somebody who unfollows and follows again counts once.
            if !(part_of_gift || group == "follow" && known) {
                self.count_event(s, &item);
            }
        }
        if item["kind"] == "event" && !part_of_gift {
            self.queue_alert(s, &item);
        }
        s.items.push_back(item.clone());
        if s.items.len() > HISTORY {
            // A busy chat doesn't push the activity out: the oldest message goes first, unless activity alone fills its part.
            let event = |i: &Value| i["kind"] == "event";
            let full = s.items.iter().filter(|i| event(i)).count() > HISTORY / 4;
            let old = s.items.iter().position(|i| event(i) == full).unwrap_or(0);
            s.items.remove(old);
        }
        self.emit(s, json!({ "t": "item", "item": item }));
        if !part_of_gift {
            self.read_aloud(s, &item);
        }
    }

    // ---------- profile pictures ----------

    fn want_face(&self, s: &mut Inner, id: &str) {
        if id.is_empty() || s.pictures.contains_key(id) || s.faceless.iter().any(|f| f == id) {
            return;
        }
        s.faceless.push_back(id.into());
        if s.faceless.len() > FACES_WAITING {
            s.faceless.pop_front();
        }
        self.faces.notify_one();
    }

    /// Asks for the pictures Twitch chat comes without, a few people at a time so nothing else has to wait for it.
    pub async fn faces(self: Arc<Self>) {
        loop {
            let next: Vec<String> = {
                let mut s = self.lock();
                let able = s.bot["action"] == "ready" && s.bot["actionVersion"].as_i64() >= Some(3);
                // The newest first: they are the ones on screen.
                if able { (0..FACES).filter_map(|_| s.faceless.pop_back()).collect() } else { vec![] }
            };
            if next.is_empty() {
                self.faces.notified().await;
                continue;
            }
            let found = self.action(json!({ "operation": "people", "platform": "Twitch", "user": next.join(",") })).await;
            if found["pictures"].is_object() {
                self.found_faces(&found["pictures"]);
            }
            // Whoever wasn't answered is asked again with their next message.
            tokio::time::sleep(Duration::from_millis(if found["error"].is_null() { 200 } else { 5000 })).await;
        }
    }
    fn found_faces(&self, found: &Value) {
        let mut s = self.lock();
        if s.pictures.len() > FACES_KNOWN {
            s.pictures.clear();
        }
        let mut shown = Map::new();
        for (id, url) in found.as_object().into_iter().flatten() {
            let url = url.as_str().filter(|u| u.starts_with("https://") && u.len() < 500).unwrap_or("");
            s.pictures.insert(id.clone(), url.into());
            if url.is_empty() {
                continue;
            }
            for i in s.items.iter_mut().filter(|i| i["source"] == "Twitch" && i["userId"] == id.as_str()) {
                i["picture"] = json!(url);
            }
            shown.insert(format!("Twitch/{id}"), json!(url));
        }
        if !shown.is_empty() {
            self.emit(&s, json!({ "t": "pictures", "pictures": shown }));
        }
    }

    // ---------- the Discord announcement ----------

    /// Settings of the announcement, the last one made, and what is on air: title, game, and each platform.
    pub fn on_air(&self) -> (Value, Value, Value) {
        let s = self.lock();
        let (live, settings) = (&s.live, &s.store.data);
        let word = |v: &Value| v.as_str().unwrap_or("").to_string();
        let info = |k: &str| PLATFORMS.iter().map(|p| word(&live["info"][p][k])).find(|t| !t.is_empty()).unwrap_or_default();
        let channel = |k: &str| PLATFORMS.iter().map(|p| s.channels.get(*p).map_or(String::new(), |c| word(&c[k]))).find(|t| !t.is_empty()).unwrap_or_default();
        let platforms: Vec<Value> = PLATFORMS.iter().filter(|p| settings["announce"]["platforms"][p] != false).filter_map(|p| {
            let (c, l) = (s.channels.get(*p)?, &live["platforms"][p]);
            let (id, login) = (word(&c["id"]), word(&c["login"]));
            let url = match *p {
                "Twitch" if !login.is_empty() => format!("https://www.twitch.tv/{login}"),
                // Kick's addresses have dashes where names have underscores.
                "Kick" if !login.is_empty() => format!("https://kick.com/{}", login.replace('_', "-")),
                "YouTube" => {
                    let chosen = word(&live["broadcast"]);
                    let it = s.broadcasts.as_array().into_iter().flatten().find(|b| b["id"] == chosen.as_str());
                    // A private or unlisted stream is nobody's business.
                    if it.is_some_and(|b| b["privacy"].as_str().is_some_and(|p| !p.eq_ignore_ascii_case("public"))) {
                        return None;
                    }
                    if !chosen.is_empty() { format!("https://www.youtube.com/watch?v={chosen}") } else if !id.is_empty() { format!("https://www.youtube.com/channel/{id}/live") } else { return None }
                }
                _ => return None,
            };
            Some(json!({ "name": p, "url": url, "live": l["live"] == true, "connected": l["connected"] == true, "viewers": l["viewers"] }))
        }).collect();
        let air = json!({
            "start": live["startedAt"], "name": channel("name"), "picture": channel("picture"), "title": info("title"), "category": info("category"), "art": info("art"), "platforms": platforms
        });
        (settings["announce"].clone(), settings["announced"].clone(), air)
    }
    pub fn keep_announced(&self, v: Value) {
        let mut s = self.lock();
        self.keep(&mut s, &json!({ "announced": v }));
    }
    /// What the pages see of it.
    pub fn announcing(&self, patch: Value) {
        let mut s = self.lock();
        let before = s.live["announce"].clone();
        for (k, v) in patch.as_object().into_iter().flatten() {
            s.live["announce"][k] = v.clone();
        }
        if s.live["announce"] != before {
            self.emit_live(&s);
        }
    }

    /// Marks rows as removed. Docks dim them; overlays drop them at once.
    fn remove(&self, s: &mut Inner, why: &str, matches: impl Fn(&Value) -> bool) {
        let mut keys = vec![];
        for i in s.items.iter_mut().filter(|i| i["removed"].is_null() && matches(i)) {
            i["removed"] = json!(why);
            keys.push(i["key"].clone());
        }
        self.unsay(s, |l| keys.contains(&l["key"]));
        if s.live["featured"].is_object() && matches(&s.live["featured"]["item"]) {
            s.live["featured"] = Value::Null;
            self.emit_live(s);
        }
        if !keys.is_empty() {
            self.emit(s, json!({ "t": "remove", "keys": keys, "why": why }));
        }
    }
    fn purge(&self, s: &mut Inner, source: &str, id: &str, login: &str) {
        let theirs = |i: &Value| i["source"] == source && ((!id.is_empty() && i["userId"] == id)
            || (!login.is_empty() && ["login", "author"].iter().any(|k| i[*k].as_str().is_some_and(|n| n.eq_ignore_ascii_case(login)))));
        s.alerts.retain(|a| !theirs(a));
        self.unsay(s, theirs);
        if theirs(&s.live["alert"]["item"]) {
            s.live["alert"] = Value::Null;
            self.emit_live(s);
        }
        let gone: Map<String, Value> = s.store.data["latest"].as_object().into_iter().flatten().filter(|(_, l)| theirs(l)).map(|(k, _)| (k.clone(), Value::Null)).collect();
        if !gone.is_empty() {
            self.keep(s, &json!({ "latest": gone }));
        }
        // Somebody banned doesn't belong in the credits either.
        s.thanks.retain(|t| t["source"] != source || !((!id.is_empty() && t["userId"] == id)
            || (!login.is_empty() && ["login", "author"].iter().any(|k| t[*k].as_str().is_some_and(|n| n.eq_ignore_ascii_case(login))))));
        self.remove(s, "banned", |i| {
            i["kind"] == "chat" && i["source"] == source
                && ((!id.is_empty() && i["userId"] == id)
                    || (!login.is_empty() && ["login", "author"].iter().any(|k| i[*k].as_str().is_some_and(|n| n.eq_ignore_ascii_case(login)))))
        });
    }

    fn find(&self, key: &str) -> Result<Value, (u16, &'static str)> {
        self.lock().items.iter().find(|i| i["key"] == key).cloned().ok_or((404, "gone"))
    }

    pub fn done(&self, key: &str, done: bool) -> Reply {
        let mut s = self.lock();
        let item = s.items.iter_mut().find(|i| i["key"] == key).ok_or((404, "gone"))?;
        item["done"] = json!(done);
        self.emit(&s, json!({ "t": "done", "key": key, "done": done }));
        Ok(json!({ "ok": true }))
    }

    /// Sends one message to the chosen chats. Each result is reported on its own.
    pub async fn send(&self, body: &Value) -> Reply {
        let text = body["text"].as_str().unwrap_or("").trim().to_string();
        if text.is_empty() {
            return Err((400, "empty"));
        }
        let reply = match body["reply"].as_str() {
            Some(key) => Some(self.find(key)?),
            None => None,
        };
        let targets: Vec<&str> = match &reply {
            // A reply goes to the chat it came from and nowhere else.
            Some(m) => PLATFORMS.into_iter().filter(|p| m["source"] == *p).collect(),
            None => PLATFORMS.into_iter().filter(|p| body["platforms"].as_array().is_some_and(|l| l.iter().any(|x| x == p))).collect(),
        };
        if targets.is_empty() {
            return Err((400, "no_target"));
        }
        let broadcast = self.lock().live["broadcast"].clone();
        let sends = targets.iter().map(|p| {
            // YouTube has no replies: name the person instead.
            let (text, thread) = match &reply {
                Some(m) if *p == "YouTube" => (format!("@{} {text}", m["author"].as_str().unwrap_or("").trim_start_matches('@')), Value::Null),
                Some(m) => (text.clone(), m["id"].clone()),
                None => (text.clone(), Value::Null),
            };
            let (platform, broadcast) = (p.to_string(), broadcast.clone());
            async move {
                let limit = if platform == "YouTube" { 200 } else { 500 };
                let result = if text.chars().count() > limit {
                    json!({ "error": "too_long" })
                } else {
                    self.action(json!({ "operation": "send", "platform": platform, "text": text, "message": thread, "broadcast": broadcast })).await
                };
                (platform, result)
            }
        });
        let results: Map<String, Value> = futures_util::future::join_all(sends).await.into_iter().collect();
        if reply.is_some() && results.values().all(|r| r["error"].is_null()) {
            let _ = self.done(body["reply"].as_str().unwrap_or(""), true);
        }
        Ok(Value::Object(results))
    }

    /// The overlay is cleaned first, whatever the platform answers.
    pub async fn moderate(&self, key: &str, act: &str) -> Reply {
        let m = self.find(key)?;
        let source = m["source"].as_str().unwrap_or("").to_string();
        let (id, login) = (m["userId"].as_str().unwrap_or(""), m["login"].as_str().unwrap_or(""));
        match act {
            "hide" | "delete" => {
                let mut s = self.lock();
                self.remove(&mut s, if act == "hide" { "hidden" } else { "deleted" }, |i| i["key"] == key);
            }
            "timeout" | "ban" if m["kind"] == "chat" && m["own"] != true => {
                let mut s = self.lock();
                self.purge(&mut s, &source, id, login);
            }
            _ => return Err((400, "invalid")),
        }
        if act == "hide" || m["test"] == true {
            return Ok(json!({ "ok": true }));
        }
        let broadcast = self.lock().live["broadcast"].clone();
        let result = self.action(json!({
            "operation": act, "platform": source, "message": m["id"], "user": id, "login": login, "seconds": 600, "broadcast": broadcast
        })).await;
        Ok(result)
    }

    // ---------- alerts, goals, latest ----------

    /// Saves something the program itself noticed. A full disk must not stop the chat.
    fn keep(&self, s: &mut Inner, patch: &Value) {
        match s.store.patch(patch) {
            Ok(()) => self.emit(s, json!({ "t": "settings", "settings": s.store.data })),
            Err(e) => crate::log::line(format!("couldn't save control.json: {e}")),
        }
    }

    fn count_event(&self, s: &mut Inner, item: &Value) {
        let kind = item["type"].as_str().unwrap_or("");
        let fresh = s.store.data["overlays"]["goal"]["fresh"] == true;
        let (latest, goal, n) = match kind {
            "follow" | "subscriber" => ("follow", "follow", 1),
            "sub" | "member" => ("sub", "sub", 1),
            // A renewal is nobody new, but it does count towards "subs in this stream".
            "resub" | "milestone" => ("sub", "sub", i64::from(fresh)),
            "gift" => ("sub", "sub", item["count"].as_i64().unwrap_or(1).max(1)),
            "raid" => ("raid", "", 0),
            _ => ("support", "", 0),
        };
        let mut patch = if item["anonymous"] == true || item["author"] == "" { json!({}) } else {
            json!({ "latest": { latest: {
                "author": item["author"], "source": item["source"], "type": kind, "count": item["count"], "amount": item["amount"], "userId": item["userId"], "login": item["login"]
            } } })
        };
        if n > 0 {
            let value = s.store.data["overlays"]["goal"][goal]["value"].as_i64().unwrap_or(0);
            patch["overlays"] = json!({ "goal": { goal: { "value": value + n } } });
        }
        self.keep(s, &patch);
    }

    /// Test events from Streamer.bot do show: that is what its test button is for. They are never counted.
    fn queue_alert(&self, s: &mut Inner, item: &Value) {
        let group = match item["type"].as_str() {
            Some("follow" | "subscriber") => "follow",
            Some("sub" | "resub" | "gift" | "member" | "milestone") => "sub",
            Some("raid") => "raid",
            Some("reward") => "reward",
            _ => "support",
        };
        // A copy may be the one that shows these.
        let o = &s.store.data["overlays"];
        if o["alert"][group] != true && !o["copies"].as_object().into_iter().flatten().any(|(id, c)| id.starts_with("alert-") && c["set"][group] == true) {
            return;
        }
        // Many follows at once (after a raid, or bots) share one alert instead of blocking the rest for minutes.
        if group == "follow" {
            if let Some(waiting) = s.alerts.iter_mut().find(|a| ["follow", "subscriber"].iter().any(|t| a["type"] == *t)) {
                waiting["others"] = json!(waiting["others"].as_i64().unwrap_or(0) + 1);
                return;
            }
        }
        if s.alerts.len() < ALERTS {
            s.alerts.push_back(item.clone());
            s.live["alertsWaiting"] = json!(s.alerts.len());
            if s.live["alertsPaused"] == true {
                self.emit_live(s);
            }
        }
    }

    /// How many sources show alerts. With none, the Live page doesn't talk about them.
    pub fn alert_page(&self, by: i64) {
        let mut s = self.lock();
        s.live["alertPages"] = json!((s.live["alertPages"].as_i64().unwrap_or(0) + by).max(0));
        self.emit_live(&s);
    }

    pub fn alert(&self, body: &Value) -> Reply {
        let mut s = self.lock();
        match body["do"].as_str() {
            Some("test") => {
                let kind = body["type"].as_str().filter(|t| ["follow", "sub", "gift", "raid", "superchat", "cheer"].contains(t)).unwrap_or("follow");
                let count = match kind { "gift" => json!(5), "raid" => json!(24), "cheer" => json!(300), _ => Value::Null };
                let text = if ["superchat", "cheer"].contains(&kind) { "¡Aguante el stream! Kappa" } else { "" };
                let source = if kind == "superchat" { "YouTube" } else { "Twitch" };
                s.alerts.push_front(json!({
                    "kind": "event", "key": format!("test/{}", uuid::Uuid::new_v4()), "source": source, "at": now(), "type": kind, "author": "Kosmik",
                    "count": count, "amount": if kind == "superchat" { "ARS 2.500" } else { "" }, "text": text, "test": true
                }));
            }
            Some("again") => {
                let key = body["key"].as_str().unwrap_or("");
                let item = s.items.iter().find(|i| i["key"] == key && i["kind"] == "event").cloned().ok_or((404, "gone"))?;
                s.alerts.push_front(item);
            }
            Some("skip") => {
                s.live["alert"] = Value::Null;
                s.alert_at = now() + ALERT_GAP;
            }
            Some("pause") => s.live["alertsPaused"] = json!(body["on"] == true),
            // Drops what waits. The one on screen finishes.
            Some("empty") => s.alerts.clear(),
            _ => return Err((400, "invalid")),
        }
        s.live["alertsWaiting"] = json!(s.alerts.len());
        self.emit_live(&s);
        Ok(json!({ "ok": true }))
    }

    /// One alert at a time. Returns whether anything changed.
    fn next_alert(&self, s: &mut Inner, t: i64) -> bool {
        if s.live["alert"].is_object() {
            if s.live["alert"]["until"].as_i64().is_some_and(|u| u > t) {
                return false;
            }
            s.live["alert"] = Value::Null;
            s.alert_at = t + ALERT_GAP;
            return true;
        }
        if s.live["alertsPaused"] == true || t < s.alert_at {
            return false;
        }
        let Some(item) = s.alerts.pop_front() else { return false };
        let seconds = s.store.data["overlays"]["alert"]["seconds"].as_i64().unwrap_or(7);
        // Behind schedule: the ones waiting get shorter turns.
        let long = if s.alerts.len() > 3 { seconds.min(4) } else { seconds } * 1000;
        s.live["alert"] = json!({ "item": item, "shownAt": t, "until": t + long });
        s.live["alertsWaiting"] = json!(s.alerts.len());
        true
    }

    // ---------- reading aloud ----------

    fn emotes_of(s: &Inner, item: &Value) -> HashSet<String> {
        let name = |e: &Value| e["name"].as_str().or(e["Name"].as_str()).map(String::from);
        let sets = &s.emotes.get(item["source"].as_str().unwrap_or("")).cloned().unwrap_or_default();
        let mut all: HashSet<String> = item["emotes"].as_array().into_iter().flatten().filter_map(name).collect();
        for group in ["ffzEmotes", "bttvEmotes", "sevenTvEmotes", "userEmotes"] {
            // Of the streamer's own, only the ones everybody has: the rest come with the message.
            let usable = |e: &&Value| group != "userEmotes" || ["youtube", "twitch_globals"].iter().any(|t| e["type"] == *t || e["Type"] == *t);
            all.extend(sets[group].as_array().into_iter().flatten().filter(usable).filter_map(name));
        }
        all
    }

    /// Whether chat and events are read right now.
    fn listening(&self, s: &Inner) -> bool {
        let cfg = &s.store.data["speech"];
        let open = self.obs.get().is_none_or(|o| o.client.connected());
        cfg["on"] == true && s.live["speech"]["muted"] != true && match cfg["when"].as_str() {
            Some("live") => !s.live["startedAt"].is_null(),
            Some("always") => true,
            _ => open,
        }
    }

    fn read_aloud(&self, s: &mut Inner, item: &Value) {
        if !self.listening(s) {
            return;
        }
        let who = format!("{}/{}", item["source"].as_str().unwrap_or(""), [&item["userId"], &item["author"]].into_iter().find_map(|v| v.as_str().filter(|t| !t.is_empty())).unwrap_or(""));
        let reroll = s.store.data["speech"]["reroll"].as_str().unwrap_or("").to_string();
        if item["type"] == "reward" && !reroll.is_empty() && item["label"].as_str().is_some_and(|l| l.eq_ignore_ascii_case(&reroll)) {
            let n = s.store.data["speech"]["rolls"][&who].as_i64().unwrap_or(0) + 1;
            self.keep(s, &json!({ "speech": { "rolls": { who: n } } }));
            return;
        }
        let emotes = Self::emotes_of(s, item);
        let cfg = &s.store.data["speech"];
        let said = if item["kind"] == "chat" { crate::speech::chat(cfg, item, &emotes, &s.spoke) } else { crate::speech::announce(cfg, item, &emotes) };
        let Some(said) = said else { return };
        let voice = crate::speech::voice(cfg, item, cfg["rolls"][&who].as_i64().unwrap_or(0));
        if item["kind"] == "chat" {
            s.spoke = item["author"].as_str().unwrap_or("").into();
        }
        self.queue_line(s, json!({
            "kind": item["kind"], "key": item["key"], "source": item["source"], "author": item["author"], "userId": item["userId"], "login": item["login"],
            "type": item["type"], "text": said, "say": said, "voice": voice
        }));
    }

    fn queue_line(&self, s: &mut Inner, mut line: Value) {
        line["id"] = json!(uuid::Uuid::new_v4().to_string());
        line["at"] = json!(now());
        s.lines.push_back(line);
        // A chat that runs away: the oldest message goes, never an event or something that was asked for.
        let limit = s.store.data["speech"]["limit"].as_u64().unwrap_or(15) as usize;
        while s.lines.len() > limit {
            let old = s.lines.iter().position(|l| l["kind"] == "chat").unwrap_or(0);
            s.lines.remove(old);
        }
        self.speech_changed(s);
    }
    fn speech_changed(&self, s: &mut Inner) {
        s.live["speech"]["waiting"] = json!(s.lines.len());
        self.emit_live(s);
        self.speech.notify_one();
    }
    fn clips(&self) -> MutexGuard<'_, Vec<(Value, Arc<Clip>)>> {
        self.clips.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Takes back what was going to be said, also in the middle of a word.
    fn unsay(&self, s: &mut Inner, which: impl Fn(&Value) -> bool) {
        let before = s.lines.len();
        s.lines.retain(|l| !which(l));
        for (_, clip) in self.clips().iter().filter(|(l, _)| which(l)) {
            clip.cancel();
        }
        if s.lines.len() != before {
            self.speech_changed(s);
        }
    }

    pub fn speech_settings(&self) -> Value {
        self.lock().store.data["speech"].clone()
    }
    /// Until something changes, or a moment passes.
    pub async fn speech_wait(&self) {
        let _ = tokio::time::timeout(Duration::from_secs(1), self.speech.notified()).await;
    }
    pub fn speech_paused(&self) -> bool {
        self.lock().live["speech"]["paused"] == true
    }
    pub fn speech_pages(&self) -> bool {
        self.lock().live["speech"]["pages"].as_i64() > Some(0)
    }
    /// The next line to make, or None while there is none or it is paused.
    pub fn speech_next(&self) -> Option<Value> {
        let mut s = self.lock();
        if s.live["speech"]["paused"] == true || s.lines.is_empty() {
            return None;
        }
        let old = now() - s.store.data["speech"]["old"].as_i64().unwrap_or(120) * 1000;
        s.lines.retain(|l| l["kind"] != "chat" || l["at"].as_i64() >= Some(old));
        let line = s.lines.pop_front().map(|mut l| {
            let cfg = &s.store.data["speech"];
            let (rush, backup) = (cfg["rush"].as_u64().unwrap_or(0) as usize, cfg["backup"].as_str().unwrap_or(""));
            if rush > 0 && s.lines.len() >= rush && !backup.is_empty() && l["kind"] == "chat" {
                l["voice"] = json!(backup);
            }
            l
        });
        s.live["speech"]["waiting"] = json!(s.lines.len());
        if line.is_none() {
            self.emit_live(&s);
        }
        line
    }
    pub fn speech_making(&self, line: &Value, clip: &Arc<Clip>) {
        let mut s = self.lock();
        let mut clips = self.clips();
        clips.retain(|(l, _)| l["id"] != line["id"]);
        clips.push((line.clone(), clip.clone()));
        drop(clips);
        // Deleted in the moment between leaving the queue and getting here.
        if line["kind"] == "chat" && line["key"].is_string() && s.items.iter().any(|i| i["key"] == line["key"] && !i["removed"].is_null()) {
            clip.cancel();
        }
        s.live["speech"]["making"] = line["id"].clone();
        self.emit_live(&s);
    }
    pub fn speech_now(&self, line: &Value, obs: bool) {
        let mut s = self.lock();
        let volume = s.store.data["speech"]["volume"].clone();
        s.live["speech"]["now"] = json!({ "id": line["id"], "key": line["key"], "kind": line["kind"], "type": line["type"], "source": line["source"], "author": line["author"], "text": line["text"], "voice": line["voice"], "obs": obs, "volume": volume });
        if s.live["speech"]["making"] == line["id"] {
            s.live["speech"]["making"] = Value::Null;
        }
        self.emit_live(&s);
    }
    pub fn speech_over(&self, line: &Value, error: Option<String>) {
        let mut s = self.lock();
        self.clips().retain(|(l, _)| l["id"] != line["id"]);
        let spoke = s.live["speech"]["now"]["id"] == line["id"];
        for k in ["now", "making"] {
            if s.live["speech"][k]["id"] == line["id"] || s.live["speech"][k] == line["id"] {
                s.live["speech"][k] = Value::Null;
            }
        }
        if let Some(e) = &error {
            crate::log::line(format!("[speech] not heard: {e}"));
        }
        if error.is_some() || spoke && line["voice"] == s.store.data["speech"]["voice"] {
            s.live["speech"]["error"] = json!(error);
        }
        self.emit_live(&s);
    }
    /// The chosen voice failed and the other one spoke for it.
    pub fn speech_trouble(&self, why: Option<String>) {
        let mut s = self.lock();
        s.live["speech"]["error"] = json!(why);
        self.emit_live(&s);
    }
    pub fn speech_page(&self, by: i64) {
        let mut s = self.lock();
        s.live["speech"]["pages"] = json!((s.live["speech"]["pages"].as_i64().unwrap_or(0) + by).max(0));
        self.emit_live(&s);
    }
    pub fn speech_compat(&self, state: Value) {
        let mut s = self.lock();
        if s.live["speech"]["compat"] != state {
            s.live["speech"]["compat"] = state;
            self.emit_live(&s);
        }
    }
    pub fn clip(&self, id: &str) -> Option<Arc<Clip>> {
        self.clips().iter().find(|(l, _)| l["id"] == id).map(|(_, c)| c.clone())
    }

    /// Somebody asked for these words: a page, a hotkey or another program.
    pub fn say(&self, text: &str, voice: Option<&str>, filter: bool) -> Reply {
        let mut s = self.lock();
        let mut cfg = s.store.data["speech"].clone();
        cfg["words"] = json!(300);
        if !filter {
            cfg["block"] = json!([]);
        }
        let said = crate::speech::words(&cfg, text, &HashSet::new()).ok_or((400, "nothing_to_say"))?;
        let voice = voice.filter(|v| !v.is_empty()).map_or_else(|| crate::speech::voice(&cfg, &json!({ "kind": "chat" }), 0), String::from);
        // The voice everybody has, not one that is drawn for a viewer.
        let voice = if cfg["each"] == true && voice != cfg["voice"] && !cfg["aliases"].as_array().is_some_and(|a| a.iter().any(|x| x["voice"] == voice.as_str())) { cfg["voice"].as_str().filter(|v| !v.is_empty()).unwrap_or(&voice).to_string() } else { voice };
        self.queue_line(&mut s, json!({ "kind": "asked", "key": null, "source": "", "author": "", "type": null, "text": said, "say": said, "voice": voice }));
        Ok(json!({ "ok": true }))
    }

    pub fn speech(&self, body: &Value) -> Reply {
        let ok = || Ok(json!({ "ok": true }));
        let id = body["id"].as_str().unwrap_or("");
        match body["do"].as_str() {
            Some("say") => self.say(body["text"].as_str().unwrap_or(""), body["voice"].as_str(), false),
            // A source in OBS takes the line, and says when it has finished.
            Some("start") => Ok(json!({ "play": self.clip(id).is_some_and(|c| c.take()) })),
            Some("played") => {
                if let Some(c) = self.clip(id) { c.played() }
                ok()
            }
            Some("skip") => {
                let now = self.lock().live["speech"]["now"]["id"].clone();
                match self.clip(now.as_str().unwrap_or("")) {
                    Some(c) => c.cancel(),
                    // Nothing is heard yet: what is being made is what would come next.
                    None => if let Some((_, c)) = self.clips().first() { c.cancel() },
                }
                ok()
            }
            Some("clear") => {
                let mut s = self.lock();
                let now = s.live["speech"]["now"]["id"].clone();
                self.unsay(&mut s, |l| l["id"] != now);
                ok()
            }
            Some(what @ ("pause" | "mute")) => {
                let mut s = self.lock();
                let on = body["on"].as_bool().unwrap_or(s.live["speech"][if what == "pause" { "paused" } else { "muted" }] != true);
                s.live["speech"][if what == "pause" { "paused" } else { "muted" }] = json!(on);
                self.speech_changed(&mut s);
                Ok(json!({ "ok": true, "on": on }))
            }
            Some("read") => {
                let item = self.find(body["key"].as_str().unwrap_or(""))?;
                let mut s = self.lock();
                let emotes = Self::emotes_of(&s, &item);
                let mut cfg = s.store.data["speech"].clone();
                // Chosen by hand, so what is usually left out doesn't count here.
                cfg["block"] = json!([]);
                cfg["events"]["on"] = json!(true);
                if let Some(kind) = crate::speech::event_of(&item) { cfg["events"][kind]["on"] = json!(true) }
                let said = if item["kind"] == "chat" { crate::speech::words(&cfg, item["text"].as_str().unwrap_or(""), &emotes) } else { crate::speech::announce(&cfg, &item, &emotes) };
                let said = said.ok_or((400, "nothing_to_say"))?;
                let who = format!("{}/{}", item["source"].as_str().unwrap_or(""), item["userId"].as_str().unwrap_or(""));
                let voice = crate::speech::voice(&cfg, &item, cfg["rolls"][&who].as_i64().unwrap_or(0));
                self.queue_line(&mut s, json!({ "kind": "asked", "key": item["key"], "source": item["source"], "author": item["author"], "userId": item["userId"], "login": item["login"], "type": item["type"], "text": said, "say": said, "voice": voice }));
                ok()
            }
            _ => Err((400, "invalid")),
        }
    }

    // ---------- what OBS sends ----------

    /// Every few seconds. None: OBS can't be asked, so nothing is known and nothing is missed.
    pub fn outputs(&self, seen: Option<Seen>, t: i64) {
        let mut s = self.lock();
        let before = s.live.clone();
        match seen {
            Some(Seen { streaming: Some(age), extras }) => {
                s.on_air = true;
                // The program was started in the middle of the stream, or Streamer.bot wasn't there when it began.
                // Only the time: credits and goals stay as they are.
                if age >= 20_000 && s.live["startedAt"].is_null() {
                    s.live["startedAt"] = json!(t - age);
                    s.from_obs = true;
                    crate::log::line(format!("OBS has been streaming for {} s: start time recovered", age / 1000));
                }
                let known = |s: &Inner| s.store.data["outputs"].as_array().into_iter().flatten().filter_map(|o| o.as_str().map(String::from)).collect::<Vec<_>>();
                let mut expected = known(&s);
                s.on_since.retain(|name, _| extras.iter().any(|(n, on)| n == name && *on));
                for (name, _) in extras.iter().filter(|(_, on)| *on) {
                    let since = *s.on_since.entry(name.clone()).or_insert(t);
                    if t - since >= KNOWN_AFTER && !expected.contains(name) && expected.len() < 12 {
                        expected.push(name.clone());
                        crate::log::line(format!("output \"{name}\" will be expected from now on"));
                        self.keep(&mut s, &json!({ "outputs": expected }));
                    }
                }
                let off: Vec<String> = expected.into_iter().filter(|n| !extras.iter().any(|(e, on)| e == n && *on)).collect();
                s.off_since.retain(|name, _| off.contains(name));
                for name in &off {
                    s.off_since.entry(name.clone()).or_insert(t);
                }
                let quiet = s.live["quiet"].as_array().cloned().unwrap_or_default();
                let missing: Vec<&String> = off.iter().filter(|n| age >= SETTLED_AFTER && t - s.off_since[*n] >= MISSED_AFTER && !quiet.contains(&json!(n))).collect();
                if s.live["missing"] != json!(missing) {
                    if !missing.is_empty() { crate::log::line(format!("expected outputs that aren't streaming: {missing:?}")) }
                    s.live["missing"] = json!(missing);
                }
            }
            other => {
                s.on_air = false;
                s.on_since.clear();
                s.off_since.clear();
                s.live["missing"] = json!([]);
                if other.is_some() {
                    s.live["quiet"] = json!([]);
                    if s.from_obs {
                        ended(&mut s, t);
                        s.from_obs = false;
                    }
                }
            }
        }
        if s.live != before {
            self.emit_live(&s);
        }
    }

    /// "Not today" lasts until the stream ends. "Forget it" until that output is used again.
    pub fn output(&self, body: &Value) -> Reply {
        let mut s = self.lock();
        let name = body["name"].as_str().filter(|n| !n.is_empty()).ok_or((400, "invalid"))?;
        let without = |list: &Value| json!(list.as_array().into_iter().flatten().filter(|n| *n != name).collect::<Vec<_>>());
        match body["do"].as_str() {
            Some("quiet") => {
                let mut quiet = without(&s.live["quiet"]);
                if let Some(l) = quiet.as_array_mut() { l.push(json!(name)) }
                s.live["quiet"] = quiet;
            }
            Some("forget") => {
                let outputs = without(&s.store.data["outputs"]);
                s.store.patch(&json!({ "outputs": outputs })).map_err(|_| (500, "not_saved"))?;
                self.emit(&s, json!({ "t": "settings", "settings": s.store.data }));
            }
            _ => return Err((400, "invalid")),
        }
        s.live["missing"] = without(&s.live["missing"]);
        self.emit_live(&s);
        Ok(json!({ "ok": true }))
    }

    // ---------- on stream ----------

    pub fn feature(&self, body: &Value) -> Reply {
        let mut s = self.lock();
        let seconds = body["seconds"].as_i64().unwrap_or_else(|| s.store.data["overlays"]["featured"]["seconds"].as_i64().unwrap_or(12)).clamp(0, 600);
        let item = if body["sample"] == true {
            json!({ "key": "sample", "kind": "chat", "source": "Twitch", "author": "Kosmik", "color": "#b79cff", "text": "¡Prueba en el stream! Kappa Test on stream", "at": now() })
        } else {
            match body["key"].as_str() {
                Some(key) => {
                    let i = s.items.iter().find(|i| i["key"] == key).ok_or((404, "gone"))?;
                    if !i["removed"].is_null() {
                        return Err((409, "removed"));
                    }
                    i.clone()
                }
                None => {
                    s.live["featured"] = Value::Null;
                    self.emit_live(&s);
                    return Ok(json!({ "ok": true }));
                }
            }
        };
        // 0 seconds pins it until it is hidden by hand.
        s.live["featured"] = json!({ "item": item, "shownAt": now(), "until": if seconds == 0 { Value::Null } else { json!(now() + seconds * 1000) } });
        self.emit_live(&s);
        Ok(json!({ "ok": true }))
    }

    pub fn timer(&self, body: &Value) -> Reply {
        let screen = body["screen"].as_str().filter(|s| *s == "timer" || SCREENS.contains(s)).ok_or((400, "invalid"))?;
        let mut s = self.lock();
        let current = s.live["timers"][screen].as_i64().filter(|t| *t > now());
        s.live["timers"][screen] = match (body["seconds"].as_i64(), body["add"].as_i64()) {
            (Some(n), _) => json!(now() + n.clamp(1, 36_000) * 1000),
            (None, Some(n)) => json!((current.unwrap_or_else(now) + n * 1000).clamp(now(), now() + 36_000_000)),
            _ => Value::Null,
        };
        self.emit_live(&s);
        Ok(json!({ "ok": true }))
    }

    /// Quick clicks from two docks must all count, so the sum happens here.
    pub fn count(&self, body: &Value) -> Reply {
        let mut s = self.lock();
        if let Some(goal) = body["goal"].as_str().filter(|g| crate::store::GOALS.contains(g)) {
            let value = s.store.data["overlays"]["goal"][goal]["value"].as_i64().unwrap_or(0);
            let next = body["to"].as_i64().unwrap_or_else(|| value.saturating_add(body["by"].as_i64().unwrap_or(1)));
            s.store.patch(&json!({ "overlays": { "goal": { goal: { "value": next.max(0) } } } })).map_err(|_| (500, "not_saved"))?;
            self.emit(&s, json!({ "t": "settings", "settings": s.store.data }));
            return Ok(json!({ "ok": true }));
        }
        let mut list = s.store.data["overlays"]["counters"].clone();
        let one = list.as_array_mut().into_iter().flatten().find(|c| c["id"] == body["id"]).ok_or((404, "invalid"))?;
        let value = body["to"].as_i64().unwrap_or_else(|| one["value"].as_i64().unwrap_or(0).saturating_add(body["by"].as_i64().unwrap_or(1)));
        one["value"] = json!(value.clamp(0, 99_999));
        s.store.patch(&json!({ "overlays": { "counters": list } })).map_err(|_| (500, "not_saved"))?;
        self.emit(&s, json!({ "t": "settings", "settings": s.store.data }));
        Ok(json!({ "ok": true }))
    }

    /// Rolls once. The overlay works out the speed from how long it has.
    /// Sample content in every overlay, to place them in OBS. Returns when it ends.
    pub fn samples(&self, on: bool) -> i64 {
        let mut s = self.lock();
        s.live["samples"] = if on { json!(now() + SAMPLES) } else { Value::Null };
        self.emit_live(&s);
        s.live["samples"].as_i64().unwrap_or(0)
    }
    pub fn sampling(&self) -> i64 {
        self.lock().live["samples"].as_i64().unwrap_or(0)
    }

    pub fn credits(&self, show: bool) -> Reply {
        let mut s = self.lock();
        s.live["credits"] = if show {
            if s.thanks.is_empty() {
                return Err((409, "no_credits"));
            }
            let names = |g: &str| s.thanks.iter().filter(|t| t["group"] == g).map(|t| json!({ "author": t["author"], "source": t["source"] })).collect::<Vec<_>>();
            let seconds = (15 + s.thanks.len() as i64 * 7 / 10).min(180);
            json!({ "support": names("support"), "raid": names("raid"), "follow": names("follow"), "startedAt": now(), "until": now() + seconds * 1000 })
        } else {
            Value::Null
        };
        self.emit_live(&s);
        Ok(json!({ "ok": true }))
    }

    pub fn hide_chat(&self, hidden: bool) -> Reply {
        let mut s = self.lock();
        // What was written before it comes back stays off the stream: it may be why it was hidden.
        if !hidden && s.live["chatHidden"] == true {
            s.live["chatSince"] = json!(now());
        }
        s.live["chatHidden"] = json!(hidden);
        if hidden {
            s.live["featured"] = Value::Null;
        }
        self.emit_live(&s);
        Ok(json!({ "ok": true }))
    }

    /// Remembers which game suggestion was used or dismissed, for every dock.
    pub fn handled(&self, profile: &Value) -> Reply {
        let mut s = self.lock();
        s.live["handled"] = json!(profile.as_str());
        self.emit_live(&s);
        Ok(json!({ "ok": true }))
    }

    pub fn poll(&self, body: &Value) -> Reply {
        let mut s = self.lock();
        match body["do"].as_str() {
            Some("start") => {
                let clean = |v: &Value, max: usize| v.as_str().unwrap_or("").trim().chars().filter(|c| !c.is_control()).take(max).collect::<String>();
                let options: Vec<Value> = body["options"].as_array().into_iter().flatten().map(|o| clean(o, 60)).filter(|o| !o.is_empty())
                    .take(5).map(|o| json!({ "text": o, "votes": 0 })).collect();
                let question = clean(&body["question"], 120);
                if question.is_empty() || options.len() < 2 {
                    return Err((400, "poll_incomplete"));
                }
                let seconds = body["seconds"].as_i64().unwrap_or(60).clamp(10, 900);
                s.votes.clear();
                s.live["poll"] = json!({ "question": question, "options": options, "total": 0, "phase": "open", "endsAt": now() + seconds * 1000, "hideAt": null });
            }
            Some("end") if s.live["poll"].is_object() => finish(&mut s),
            Some("hide") => s.live["poll"] = Value::Null,
            _ => return Err((409, "invalid")),
        }
        self.emit_live(&s);
        Ok(json!({ "ok": true }))
    }

    pub fn tick(&self, votes_changed: &mut usize) {
        let mut s = self.lock();
        let t = now();
        let mut changed = self.next_alert(&mut s, t);
        if s.live["featured"]["until"].as_i64().is_some_and(|u| u <= t) {
            s.live["featured"] = Value::Null;
            changed = true;
        }
        if s.live["credits"]["until"].as_i64().is_some_and(|u| u <= t) {
            s.live["credits"] = Value::Null;
            changed = true;
        }
        if s.live["samples"].as_i64().is_some_and(|u| u <= t) {
            s.live["samples"] = Value::Null;
            changed = true;
        }
        if s.live["poll"].is_object() {
            let ends = s.live["poll"]["endsAt"].as_i64().unwrap_or(0);
            match s.live["poll"]["phase"].as_str() {
                Some("open") if ends <= t => { s.live["poll"]["phase"] = json!("closing"); changed = true; }
                Some("closing") if ends + LATE_VOTES <= t => { finish(&mut s); changed = true; }
                Some("done") if s.live["poll"]["hideAt"].as_i64().is_some_and(|h| h <= t) => { s.live["poll"] = Value::Null; changed = true; }
                _ => {}
            }
            let count = if s.live["poll"].is_object() { tally(&mut s) } else { 0 };
            changed |= count != *votes_changed;
            *votes_changed = count;
        }
        if changed {
            self.emit_live(&s);
        }
    }

    // ---------- music ----------

    pub fn any_player(&self) -> bool {
        self.lock().store.data["overlays"]["song"]["any"] == true
    }
    pub fn music(&self, mut song: Value, art: Option<Art>) {
        let mut s = self.lock();
        let same = ["title", "artist", "album"].iter().all(|k| s.music[k] == song[k]);
        if song.is_object() {
            song["art"] = match &art {
                Some(a) => json!(a.id),
                None if same => s.music["art"].clone(),
                None => Value::Null,
            };
        }
        if let Some(a) = art {
            s.art = Some(a);
        }
        if media::differs(&s.music, &song) || s.music["art"] != song["art"] {
            s.music = song;
            self.emit(&s, json!({ "t": "music", "music": s.music }));
        }
    }
    pub fn art(&self, id: &str) -> Option<(&'static str, Vec<u8>)> {
        self.lock().art.as_ref().filter(|a| a.id == id).map(|a| (a.mime, a.bytes.clone()))
    }

    // ---------- Twitch tools ----------

    pub async fn moment(&self, note: &str) -> Reply {
        let (at, offset, game, clip, replay) = {
            let s = self.lock();
            let at = now();
            let game = PLATFORMS.iter().find_map(|p| s.live["info"][p]["category"].as_str().filter(|c| !c.is_empty())).unwrap_or("").to_string();
            (at, s.live["startedAt"].as_i64().map(|t| (at - t) / 1000), game, s.store.data["clip"] == true, s.store.data["replay"] == true)
        };
        // Saved here first: the moment survives whatever Twitch and OBS answer.
        {
            let mut s = self.lock();
            let mut list = s.store.data["moments"].as_array().cloned().unwrap_or_default();
            list.push(json!({ "at": at, "offset": offset, "note": note, "game": game }));
            s.store.patch(&json!({ "moments": list })).map_err(|e| {
                crate::log::line(format!("couldn't save control.json: {e}"));
                (500, "not_saved")
            })?;
            self.emit(&s, json!({ "t": "settings", "settings": s.store.data }));
        }
        let twitch = async {
            let r = self.action(json!({ "operation": "moment", "platform": "Twitch", "text": note, "clip": clip })).await;
            self.complete(at, json!({ "marker": r["marker"] == true, "clip": r["clip"].as_str().unwrap_or("") }));
            r
        };
        let replay = async {
            let obs = self.obs.get().filter(|_| replay)?;
            let (state, path) = crate::obs::replay(obs).await;
            if !path.is_empty() {
                self.complete(at, json!({ "replay": path }));
            }
            Some(state)
        };
        let (mut result, replay) = tokio::join!(twitch, replay);
        if result.is_object() {
            result["replay"] = json!(replay);
        }
        Ok(result)
    }

    /// Adds what came later to a moment. Its note may have changed meanwhile, and a deleted one stays deleted.
    fn complete(&self, at: i64, found: Value) {
        let mut s = self.lock();
        let mut list = s.store.data["moments"].clone();
        let Some(m) = list.as_array_mut().into_iter().flatten().find(|m| m["at"] == at) else { return };
        for (k, v) in found.as_object().into_iter().flatten() {
            m[k] = v.clone();
        }
        self.keep(&mut s, &json!({ "moments": list }));
    }

    pub async fn twitch(&self, body: &Value) -> Reply {
        let login: String = body["login"].as_str().unwrap_or("").trim().trim_start_matches('@').chars().take(25).collect();
        let valid = !login.is_empty() && login.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let payload = match body["do"].as_str() {
            Some("ad") => json!({ "operation": "ad", "platform": "Twitch", "seconds": body["seconds"].as_i64().unwrap_or(60).clamp(30, 180) }),
            Some(op @ ("raid" | "shoutout")) if valid => json!({ "operation": op, "platform": "Twitch", "login": login }),
            Some("unraid") => json!({ "operation": "unraid", "platform": "Twitch" }),
            _ => return Err((400, "invalid")),
        };
        Ok(self.action(payload).await)
    }

    // ---------- Layouts ----------

    pub fn layouts(&self, mut view: Value) {
        let mut s = self.lock();
        let same = ["online", "active", "wanted"].iter().all(|k| s.layouts[*k] == view[*k]);
        view["since"] = if same { s.layouts["since"].clone() } else { json!(now()) };
        if s.layouts != view {
            s.layouts = view;
            self.emit(&s, json!({ "t": "layouts", "layouts": s.layouts }));
        }
    }
}

fn ended(s: &mut Inner, t: i64) {
    s.stopped = t;
    s.live["startedAt"] = Value::Null;
    // "Not now" was about this stream.
    s.live["handled"] = Value::Null;
}

fn vote(s: &mut Inner, item: &Value) -> bool {
    if !matches!(s.live["poll"]["phase"].as_str(), Some("open" | "closing")) {
        return false;
    }
    let text = item["text"].as_str().unwrap_or("").trim();
    let text = text.strip_prefix('!').unwrap_or(text);
    let options = s.live["poll"]["options"].as_array().map_or(0, Vec::len);
    let Some(n) = text.parse::<usize>().ok().filter(|n| text.len() == 1 && (1..=options).contains(n)) else { return false };
    let who = [&item["userId"], &item["login"], &item["author"]].into_iter().filter_map(Value::as_str).find(|v| !v.is_empty()).unwrap_or("");
    // One vote per account. A later vote replaces the earlier one.
    s.votes.insert(format!("{}/{who}", item["source"].as_str().unwrap_or("")), n - 1);
    true
}
/// Counts the votes into the poll and returns a number that changes when any vote does.
fn tally(s: &mut Inner) -> usize {
    let mut counts = [0usize; 5];
    for n in s.votes.values() {
        counts[*n] += 1;
    }
    if s.live["poll"]["phase"] != "done" {
        for (i, o) in s.live["poll"]["options"].as_array_mut().into_iter().flatten().enumerate() {
            o["votes"] = json!(counts[i]);
        }
        s.live["poll"]["total"] = json!(s.votes.len());
    }
    counts.iter().fold(0, |sum, n| sum.wrapping_mul(100_003).wrapping_add(*n))
}
fn finish(s: &mut Inner) {
    tally(s);
    s.live["poll"]["phase"] = json!("done");
    s.live["poll"]["hideAt"] = json!(now() + RESULTS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events;

    fn hub() -> (Arc<Hub>, mpsc::UnboundedReceiver<Cmd>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("kc-hub-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (hub, rx) = Hub::new(Store::load(&dir), format!("Kosmik Control test {}", dir.display()), None);
        (hub, rx, dir)
    }
    fn say(hub: &Hub, source: &str, id: &str, user: &str, text: &str) {
        let kind = if source == "YouTube" { "Message" } else { "ChatMessage" };
        for s in events::read(source, kind, &json!({"messageId":id,"eventId":id,"text":text,"message":text,"user":{"id":user,"login":user,"name":user}}), now()) {
            hub.signal(s);
        }
    }

    #[test]
    fn a_ban_removes_every_row_and_the_featured_message_on_that_platform_only() {
        let (hub, _rx, _) = hub();
        say(&hub, "Twitch", "1", "troll", "a");
        say(&hub, "Twitch", "2", "troll", "b");
        say(&hub, "Kick", "3", "troll", "c");
        hub.feature(&json!({"key":"Twitch/2"})).unwrap();
        hub.signal(Signal::Purge { source: "Twitch".into(), id: "troll".into(), login: String::new() });
        let s = hub.lock();
        assert_eq!(s.items.iter().map(|i| i["removed"].is_null()).collect::<Vec<_>>(), [false, false, true]);
        assert!(s.live["featured"].is_null());
        drop(s);
        assert_eq!(hub.feature(&json!({"key":"Twitch/2"})), Err((409, "removed")));
    }

    #[test]
    fn credits_thank_everyone_once_except_whoever_was_banned() {
        let (hub, _rx, _) = hub();
        assert_eq!(hub.credits(true), Err((409, "no_credits")));
        for (kind, id, name) in [("Sub", "1", "Ana"), ("Cheer", "2", "Ana"), ("Follow", "3", "Troll"), ("Raid", "4", "Beto")] {
            let data = json!({"eventId":id,"user":{"id":name,"name":name,"login":name},"targetUser":{"id":name,"name":name},"from_broadcaster_user_name":name});
            for s in events::read("Twitch", kind, &data, now()) { hub.signal(s); }
        }
        hub.signal(Signal::Purge { source: "Twitch".into(), id: String::new(), login: "troll".into() });
        hub.credits(true).unwrap();
        // A cut in the middle keeps the names; a new stream starts clean.
        hub.lock().stopped = now();
        hub.signal(Signal::Streaming(true));
        assert_eq!(hub.lock().thanks.len(), 2);
        hub.signal(Signal::Streaming(false));
        hub.lock().stopped = 0;
        hub.signal(Signal::Streaming(true));
        assert!(hub.lock().thanks.is_empty());
        let c = hub.lock().live["credits"].clone();
        assert_eq!((c["support"].as_array().unwrap().len(), c["raid"][0]["author"].as_str(), c["follow"].as_array().unwrap().len()), (1, Some("Beto"), 0));
    }

    #[test]
    fn a_suite_restarted_mid_stream_gets_the_start_time_back_and_keeps_the_rest() {
        let (hub, _rx, _) = hub();
        let on = |age: i64| Some(Seen { streaming: Some(age), extras: vec![] });
        let off = || Some(Seen { streaming: None, extras: vec![] });
        hub.patch(&json!({ "overlays": { "goal": { "fresh": true, "follow": { "value": 7 } } } })).unwrap();
        hub.lock().thanks.push(json!({}));
        let started = || hub.lock().live["startedAt"].clone();
        hub.outputs(on(5_000), 1_000_000);
        assert!(started().is_null(), "the real start is about to say it");
        hub.outputs(on(600_000), 1_010_000);
        assert_eq!(started(), 410_000);
        assert_eq!(hub.lock().thanks.len(), 1);
        assert_eq!(hub.lock().store.data["overlays"]["goal"]["follow"]["value"], 7);
        // Streamer.bot isn't connected to OBS: that says nothing.
        hub.lock().bot["action"] = json!("ready");
        hub.lock().bot["actionVersion"] = json!(3);
        let _on_a_runtime = tokio::runtime::Runtime::new().unwrap();
        let _enter = _on_a_runtime.enter();
        hub.action_ready(3, Some(false));
        assert_eq!(started(), 410_000);
        hub.outputs(None, 1_020_000);
        assert_eq!(started(), 410_000, "OBS not answering isn't the end");
        hub.handled(&json!("game")).unwrap();
        hub.outputs(off(), 1_030_000);
        assert!(started().is_null() && hub.lock().live["handled"].is_null());
        // A start time that Streamer.bot gave is Streamer.bot's to end.
        hub.signal(Signal::Streaming(true));
        hub.handled(&json!("game")).unwrap();
        hub.outputs(off(), now());
        assert!(!started().is_null());
        hub.signal(Signal::Streaming(false));
        assert!(started().is_null() && hub.lock().live["handled"].is_null());
    }

    #[test]
    fn an_output_that_usually_streams_is_missed() {
        let (hub, _rx, _) = hub();
        let missing = || hub.lock().live["missing"].clone();
        let known = || hub.lock().store.data["outputs"].clone();
        // A stream of `to` seconds that looks every ten, with the vertical output as `on` says at each moment.
        let stream = |from: i64, to: i64, on: &dyn Fn(i64) -> Option<bool>| {
            for age in (from..=to).step_by(10) {
                let extras = on(age).map(|on| ("Vertical".to_string(), on)).into_iter().collect();
                hub.outputs(Some(Seen { streaming: Some(age * 1000), extras }), age * 1000);
            }
        };
        let end = || hub.outputs(Some(Seen { streaming: None, extras: vec![("Vertical".into(), false)] }), 0);
        stream(0, 300, &|age| Some(age < 50));
        assert_eq!(known(), json!([]), "a short try isn't a habit");
        end();
        stream(0, 300, &|age| Some(age >= 90));
        assert_eq!((known(), missing()), (json!(["Vertical"]), json!([])));
        end();
        assert_eq!(missing(), json!([]), "stopped with the rest");
        for absent in [None, Some(false)] {
            stream(0, 110, &|_| absent);
            assert_eq!(missing(), json!([]), "still time to start it");
            stream(120, 120, &|_| absent);
            assert_eq!(missing(), json!(["Vertical"]));
            stream(130, 130, &|_| Some(true));
            assert_eq!(missing(), json!([]), "there it is");
            stream(140, 160, &|_| absent);
            assert_eq!(missing(), json!([]), "a short cut");
            stream(170, 170, &|_| absent);
            assert_eq!(missing(), json!(["Vertical"]));
            hub.outputs(None, 175_000);
            assert_eq!(missing(), json!([]), "OBS is gone");
            end();
        }
        stream(0, 150, &|_| None);
        hub.output(&json!({ "do": "quiet", "name": "Vertical" })).unwrap();
        stream(160, 300, &|_| None);
        assert_eq!(missing(), json!([]));
        end();
        stream(0, 150, &|_| None);
        assert_eq!(missing(), json!(["Vertical"]), "another day");
        hub.output(&json!({ "do": "forget", "name": "Vertical" })).unwrap();
        stream(160, 300, &|_| None);
        assert_eq!((missing(), known()), (json!([]), json!([])));
    }

    #[tokio::test]
    async fn a_moment_keeps_its_note_and_stays_deleted_while_twitch_answers() {
        let (hub, mut rx, _) = hub();
        let moments = || hub.lock().store.data["moments"].as_array().unwrap().clone();
        for delete in [false, true] {
            let (saving, h) = (hub.clone(), hub.clone());
            let going = tokio::spawn(async move { saving.moment("").await });
            let Some(Cmd::Action { reply, .. }) = rx.recv().await else { panic!("no action") };
            let mut list = h.lock().store.data["moments"].clone();
            if delete { list = json!([]) } else { list[0]["note"] = json!("jump") }
            h.patch(&json!({ "moments": list })).unwrap();
            let _ = reply.send(json!({ "marker": true, "clip": "https://clips.twitch.tv/x" }));
            let r = going.await.unwrap().unwrap();
            assert!(r["replay"].is_null(), "no OBS here");
            if delete {
                assert!(moments().is_empty());
            } else {
                assert_eq!((moments()[0]["note"].as_str(), moments()[0]["marker"].as_bool()), (Some("jump"), Some(true)));
            }
        }
    }

    fn happen(hub: &Hub, source: &str, kind: &str, id: &str, name: &str, extra: Value) {
        let mut data = json!({"eventId":id,"user":{"id":name,"name":name,"login":name},"targetUser":{"id":name,"name":name},"from_broadcaster_user_name":name});
        for (k, v) in extra.as_object().into_iter().flatten() { data[k] = v.clone(); }
        for s in events::read(source, kind, &data, now()) { hub.signal(s); }
    }

    #[test]
    fn alerts_take_turns_and_a_wave_of_follows_shares_one() {
        let (hub, _rx, _) = hub();
        let on_stream = || hub.lock().live["alert"]["item"].clone();
        let next = || {
            let mut s = hub.lock();
            s.live["alert"] = Value::Null;
            s.alert_at = 0;
            drop(s);
            hub.tick(&mut 0);
        };
        for (i, name) in ["Ana", "Beto", "Clara"].iter().enumerate() { happen(&hub, "Twitch", "Follow", &i.to_string(), name, json!({})); }
        happen(&hub, "Twitch", "Raid", "r", "Dani", json!({"viewers":9}));
        next();
        assert_eq!((on_stream()["author"].clone(), on_stream()["others"].clone()), (json!("Ana"), json!(2)));
        assert_eq!(hub.lock().live["alertsWaiting"], 1);
        hub.tick(&mut 0);
        assert_eq!(on_stream()["author"], "Ana", "still its turn");
        hub.alert(&json!({"do":"pause","on":true})).unwrap();
        next();
        assert!(on_stream().is_null(), "paused: the raid waits");
        hub.alert(&json!({"do":"pause","on":false})).unwrap();
        next();
        assert_eq!(on_stream()["author"], "Dani");
        // Rewards are off unless asked for. Test events show, and count for nothing.
        happen(&hub, "Twitch", "RewardRedemption", "w", "Eva", json!({}));
        happen(&hub, "Twitch", "Follow", "t", "Tester", json!({"isTest":true}));
        assert_eq!(hub.lock().alerts.len(), 1);
        assert_eq!(hub.lock().store.data["overlays"]["goal"]["follow"]["value"], 3);
        hub.alert(&json!({"do":"again","key":"Twitch/Raid/r"})).unwrap();
        next();
        assert_eq!(on_stream()["author"], "Dani");
        assert_eq!(hub.alert(&json!({"do":"again","key":"nope"})), Err((404, "gone")));
    }

    #[test]
    fn a_banned_follower_leaves_the_alerts_and_the_latest_names() {
        let (hub, _rx, _) = hub();
        happen(&hub, "Twitch", "Follow", "1", "Troll", json!({}));
        hub.tick(&mut 0);
        happen(&hub, "Twitch", "Follow", "2", "troll", json!({}));
        assert_eq!(hub.lock().store.data["latest"]["follow"]["source"], "Twitch");
        hub.signal(Signal::Purge { source: "Twitch".into(), id: String::new(), login: "troll".into() });
        let s = hub.lock();
        assert!(s.live["alert"].is_null() && s.alerts.is_empty() && s.store.data["latest"]["follow"].is_null());
    }

    #[test]
    fn goals_count_people_and_gifts_once() {
        let (hub, _rx, _) = hub();
        let goal = |k: &str| hub.lock().store.data["overlays"]["goal"][k]["value"].as_i64().unwrap();
        happen(&hub, "Twitch", "Follow", "1", "Ana", json!({}));
        happen(&hub, "Twitch", "Follow", "2", "Ana", json!({}));
        happen(&hub, "YouTube", "NewSubscriber", "3", "Ana", json!({}));
        assert_eq!(goal("follow"), 2, "following twice is once; another platform is another follow");
        happen(&hub, "Kick", "MassGiftSubscription", "4", "Beto", json!({"recipients":[1,2,3]}));
        for i in 5..8 { happen(&hub, "Kick", "GiftSubscription", &i.to_string(), "Beto", json!({})); }
        happen(&hub, "Kick", "GiftSubscription", "8", "Clara", json!({}));
        happen(&hub, "Twitch", "GiftBomb", "9", "", json!({"isAnonymous":true,"total":2}));
        assert_eq!(goal("sub"), 6);
        assert_eq!(hub.lock().store.data["latest"]["sub"]["author"], "Clara");
        happen(&hub, "Twitch", "ReSub", "10", "Dani", json!({"cumulativeMonths":4}));
        assert_eq!(goal("sub"), 6, "a renewal is nobody new");
        hub.count(&json!({"goal":"custom","by":3})).unwrap();
        hub.patch(&json!({"overlays":{"goal":{"fresh":true}}})).unwrap();
        hub.signal(Signal::Streaming(true));
        assert_eq!((goal("follow"), goal("sub"), goal("custom")), (0, 0, 0));
        happen(&hub, "Twitch", "ReSub", "11", "Dani", json!({"cumulativeMonths":5}));
        assert_eq!(goal("sub"), 1);
    }

    #[test]
    fn samples_end_by_themselves_and_when_the_stream_starts() {
        let (hub, _rx, _) = hub();
        assert!(hub.samples(true) > now() && hub.sampling() > 0);
        hub.signal(Signal::Streaming(true));
        assert_eq!(hub.sampling(), 0);
        hub.samples(true);
        hub.lock().live["samples"] = json!(now() - 1);
        hub.tick(&mut 0);
        assert_eq!(hub.sampling(), 0);
    }

    #[test]
    fn every_click_on_a_counter_counts() {
        let (hub, _rx, _) = hub();
        hub.patch(&json!({"overlays":{"counters":[{"id":"a","name":"Muertes","value":1}]}})).unwrap();
        for by in [1, 1, -1] { hub.count(&json!({"id":"a","by":by})).unwrap(); }
        assert_eq!(hub.lock().store.data["overlays"]["counters"][0]["value"], 2);
        hub.count(&json!({"id":"a","by":-9})).unwrap();
        assert_eq!(hub.lock().store.data["overlays"]["counters"][0]["value"], 0);
        assert_eq!(hub.count(&json!({"id":"b"})), Err((404, "invalid")));
    }

    #[test]
    fn a_song_keeps_its_cover_and_never_borrows_the_last_one() {
        let (hub, _rx, _) = hub();
        let art = |id: &str| Some(Art { id: id.into(), mime: "image/png", bytes: vec![1] });
        let song = |t: &str| json!({"title":t,"artist":"x","album":"","playing":true,"position":0,"at":0,"duration":1});
        hub.music(song("one"), art("a"));
        hub.music(song("one"), None);
        assert_eq!(hub.lock().music["art"], "a");
        assert!(hub.art("a").is_some() && hub.art("b").is_none());
        hub.music(song("two"), None);
        assert!(hub.lock().music["art"].is_null());
        hub.music(Value::Null, None);
        assert!(hub.lock().music.is_null());
    }

    #[test]
    fn mentioning_the_channel_highlights_the_message() {
        let (hub, _rx, _) = hub();
        hub.accounts(&json!({"platforms":{"twitch":{"broadcastUser":"Kosmik"}},"connected":["twitch"]}));
        for (id, text) in [("1", "hola @kosmik, buenas"), ("2", "@kosmikfan hola"), ("3", "kosmik")] {
            say(&hub, "Kick", id, "ana", text);
        }
        assert_eq!(hub.lock().items.iter().map(|i| i["highlight"] == true).collect::<Vec<_>>(), [true, false, false]);
    }

    #[tokio::test]
    async fn twitch_pictures_are_looked_up_once_and_only_when_a_chat_shows_them() {
        let (hub, mut rx, _) = hub();
        tokio::spawn(hub.clone().faces());
        hub.action_ready(3, None);
        say(&hub, "Twitch", "a", "7", "hola");
        // Reading the titles is the only thing asked for.
        let people = |cmd: Option<Cmd>| match cmd { Some(Cmd::Action { payload, reply }) if payload["operation"] == "people" => Some((payload["user"].as_str().unwrap().to_string(), reply)), _ => None };
        while let Ok(Some(cmd)) = tokio::time::timeout(Duration::from_millis(100), rx.recv()).await {
            assert!(people(Some(cmd)).is_none());
        }
        hub.patch(&json!({"overlays":{"copies":{"chat-k3x9":{"set":{"pictures":"round"}}}}})).unwrap();
        let (who, reply) = people(rx.recv().await).unwrap();
        assert_eq!(who, "7");
        reply.send(json!({ "pictures": { "7": "https://p.example/7.png" } })).unwrap();
        let picture = |hub: &Hub| hub.lock().items.back().unwrap()["picture"].clone();
        for _ in 0..50 {
            if picture(&hub) != "" { break }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(picture(&hub), "https://p.example/7.png");
        say(&hub, "Twitch", "b", "7", "otra");
        assert_eq!(picture(&hub), "https://p.example/7.png");
        say(&hub, "Kick", "c", "8", "de kick");
        assert!(tokio::time::timeout(Duration::from_millis(400), rx.recv()).await.is_err(), "asked again");
    }

    #[test]
    fn a_busy_chat_keeps_the_activity() {
        let (hub, _rx, _) = hub();
        hub.signal(Signal::Item(json!({"kind":"event","key":"follow","source":"Kick","type":"follow","author":"Ana"})));
        for i in 0..HISTORY + 50 {
            say(&hub, "Twitch", &i.to_string(), "ana", "hola");
        }
        let s = hub.lock();
        assert_eq!((s.items.len(), &s.items[0]["key"]), (HISTORY, &json!("follow")));
    }

    #[test]
    fn own_words_sent_everywhere_become_one_row() {
        let (hub, _rx, _) = hub();
        hub.accounts(&json!({"platforms":{"twitch":{"broadcastUserId":7},"kick":{"broadcasterLogin":"Me"},"youtube":{"broadcastUserId":"UC1"}},"connected":["twitch"],"disconnected":["kick"]}));
        say(&hub, "Twitch", "1", "7", "hola");
        say(&hub, "Kick", "2", "me", "hola");
        say(&hub, "YouTube", "3", "UC1", "hola");
        say(&hub, "Kick", "4", "someone", "hola");
        let s = hub.lock();
        assert_eq!(s.items.len(), 2);
        assert_eq!(s.items[0]["also"], json!(["Kick", "YouTube"]));
        assert!(s.items[1]["own"] == false && s.live["platforms"]["Kick"]["connected"] == true);
    }

    #[test]
    fn polls_count_one_changeable_vote_per_account_across_platforms() {
        let (hub, _rx, _) = hub();
        assert!(hub.poll(&json!({"do":"start","question":"?","options":["a"]})).is_err());
        hub.poll(&json!({"do":"start","question":"¿Qué jugamos?","options":["LoL","Minecraft"," "],"seconds":60})).unwrap();
        say(&hub, "Twitch", "1", "ana", "1");
        say(&hub, "Twitch", "2", "ana", "!2");
        say(&hub, "Kick", "3", "ana", "2");
        say(&hub, "YouTube", "4", "bob", "1 obvio");
        say(&hub, "YouTube", "5", "bob", "3");
        let mut seen = 0;
        hub.tick(&mut seen);
        let poll = hub.lock().live["poll"].clone();
        assert_eq!((poll["options"][0]["votes"].as_i64(), poll["options"][1]["votes"].as_i64(), poll["total"].as_i64()), (Some(0), Some(2), Some(2)));
        hub.poll(&json!({"do":"end"})).unwrap();
        say(&hub, "Kick", "6", "late", "1");
        hub.tick(&mut seen);
        assert_eq!(hub.lock().live["poll"]["total"], 2);
    }

    #[test]
    fn a_poll_leaves_nothing_behind_when_its_results_go_away() {
        let (hub, _rx, _) = hub();
        hub.poll(&json!({"do":"start","question":"?","options":["a","b"]})).unwrap();
        say(&hub, "Twitch", "1", "ana", "1");
        hub.poll(&json!({"do":"end"})).unwrap();
        hub.lock().live["poll"]["hideAt"] = json!(now() - 1);
        let mut seen = 0;
        hub.tick(&mut seen);
        assert!(hub.lock().live["poll"].is_null());
        hub.tick(&mut seen);
        assert!(hub.lock().live["poll"].is_null());
    }

    #[test]
    fn showing_the_chat_again_leaves_out_what_came_before() {
        let (hub, _rx, _) = hub();
        hub.hide_chat(false).unwrap();
        assert!(hub.lock().live["chatSince"].is_null(), "it wasn't hidden");
        hub.hide_chat(true).unwrap();
        say(&hub, "Twitch", "1", "ana", "hidden");
        hub.hide_chat(false).unwrap();
        let s = hub.lock();
        assert!(s.live["chatSince"].as_i64() >= s.items[0]["at"].as_i64());
    }

    #[test]
    fn one_broadcast_is_chosen_alone_but_several_wait_for_a_choice() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _in = rt.enter();
        let (hub, _rx, _) = hub();
        hub.broadcasts(&json!([{"id":"a","status":"live"},{"id":"old","status":"complete"}]));
        assert_eq!(hub.lock().live["broadcast"], "a");
        hub.broadcasts(&json!([{"id":"b"},{"id":"c"}]));
        assert_eq!(hub.lock().live["broadcast"], "");
        assert!(hub.choose_broadcast("a").is_err());
        hub.choose_broadcast("c").unwrap();
        hub.broadcasts(&json!([{"id":"b"},{"id":"c"}]));
        assert_eq!(hub.lock().live["broadcast"], "c");
    }

    #[test]
    fn featured_and_timers_expire_or_stay_as_asked() {
        let (hub, _rx, _) = hub();
        say(&hub, "Twitch", "1", "ana", "hola");
        hub.feature(&json!({"key":"Twitch/1","seconds":0})).unwrap();
        hub.tick(&mut 0);
        assert!(hub.lock().live["featured"].is_object());
        hub.lock().live["featured"]["until"] = json!(now() - 1);
        hub.tick(&mut 0);
        assert!(hub.lock().live["featured"].is_null());
        hub.timer(&json!({"screen":"brb","seconds":60})).unwrap();
        hub.timer(&json!({"screen":"brb","add":60})).unwrap();
        let left = hub.lock().live["timers"]["brb"].as_i64().unwrap() - now();
        assert!((118_000..=120_000).contains(&left));
        assert!(hub.timer(&json!({"screen":"nope","seconds":5})).is_err());
        hub.timer(&json!({"screen":"brb"})).unwrap();
        assert!(hub.lock().live["timers"]["brb"].is_null());
    }

    #[tokio::test]
    async fn replies_go_only_to_their_own_chat_and_failures_stay_separate() {
        let (hub, mut rx, _) = hub();
        say(&hub, "YouTube", "y", "ana", "hola?");
        let seen = tokio::spawn(async move {
            let mut seen = vec![];
            while let Some(cmd) = rx.recv().await {
                if let Cmd::Action { payload, reply } = cmd {
                    let _ = reply.send(if payload["platform"] == "Kick" { json!({"error":"failed"}) } else { json!({}) });
                    seen.push(payload);
                }
                if seen.len() == 4 { break }
            }
            seen
        });
        hub.send(&json!({"text":"buenas","reply":"YouTube/y","platforms":["Twitch","Kick"]})).await.unwrap();
        let all = hub.send(&json!({"text":"x".repeat(100),"platforms":["Twitch","Kick","YouTube"]})).await.unwrap();
        let seen = seen.await.unwrap();
        assert_eq!((seen[0]["platform"].as_str(), seen[0]["text"].as_str()), (Some("YouTube"), Some("@ana buenas")));
        assert!(all["Kick"]["error"] == "failed" && all["Twitch"]["error"].is_null());
        assert_eq!(hub.lock().items[0]["done"], true);
        let long = hub.send(&json!({"text":"x".repeat(201),"platforms":["YouTube"]})).await.unwrap();
        assert_eq!(long["YouTube"]["error"], "too_long");
        assert!(hub.send(&json!({"text":"x","platforms":["Discord"]})).await.is_err());
    }

    #[tokio::test]
    async fn moderation_cleans_the_overlay_even_when_the_platform_refuses() {
        let (hub, rx, _) = hub();
        drop(rx);
        say(&hub, "Kick", "1", "troll", "bad");
        let r = hub.moderate("Kick/1", "ban").await.unwrap();
        assert_eq!(r["error"], "disconnected");
        assert_eq!(hub.lock().items[0]["removed"], "banned");
        assert!(hub.moderate("Kick/1", "explode").await.is_err());
    }

    fn aloud(patch: Value) -> Arc<Hub> {
        let (hub, _rx, _) = hub();
        hub.patch(&json!({ "speech": { "on": true, "when": "always", "voice": "server:a" } })).unwrap();
        hub.patch(&json!({ "speech": patch })).unwrap();
        hub
    }
    fn waiting(hub: &Hub) -> Vec<String> {
        hub.lock().lines.iter().map(|l| l["say"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn the_queue_keeps_the_newest_and_forgets_what_was_deleted() {
        let hub = aloud(json!({ "limit": 3, "platforms": { "Kick": false } }));
        say(&hub, "Twitch", "1", "ana", "uno");
        say(&hub, "Kick", "2", "ana", "en kick no");
        say(&hub, "Twitch", "3", "ana", "!comando");
        say(&hub, "Twitch", "4", "troll", "dos");
        say(&hub, "YouTube", "5", "beto", "tres");
        assert_eq!(waiting(&hub), ["uno", "dos", "tres"]);
        for s in events::read("Twitch", "Follow", &json!({ "eventId": "f", "user": { "id": "x", "name": "Clara", "login": "clara" } }), now()) { hub.signal(s); }
        assert_eq!(waiting(&hub), ["dos", "tres", "Clara te empezó a seguir"], "the oldest message makes room");
        hub.signal(Signal::Purge { source: "Twitch".into(), id: "troll".into(), login: String::new() });
        assert_eq!(waiting(&hub), ["tres", "Clara te empezó a seguir"]);
        // The one being heard is cut too.
        let (line, clip) = (hub.speech_next().unwrap(), Arc::new(Clip::default()));
        hub.speech_making(&line, &clip);
        hub.speech_now(&line, false);
        hub.signal(Signal::Purge { source: "YouTube".into(), id: "beto".into(), login: String::new() });
        assert!(clip.cancelled());
        hub.speech_over(&line, None);
        assert!(hub.lock().live["speech"]["now"].is_null());
        hub.speech(&json!({ "do": "mute" })).unwrap();
        say(&hub, "Twitch", "6", "ana", "callado");
        hub.speech(&json!({ "do": "clear" })).unwrap();
        assert_eq!(waiting(&hub), Vec::<String>::new());
        // Asked for by hand, it speaks even muted.
        hub.speech(&json!({ "do": "read", "key": "Twitch/6" })).unwrap();
        assert_eq!(waiting(&hub), ["callado"]);
    }

    #[test]
    fn a_long_queue_hurries_old_messages_expire_and_the_reward_changes_the_voice() {
        let hub = aloud(json!({ "backup": "pc:b", "rush": 2, "each": true, "pool": ["server:x", "server:y"], "reroll": "Reroll Voice" }));
        for i in 0..3 { say(&hub, "Twitch", &i.to_string(), "ana", &format!("mensaje {i}")); }
        let (first, second) = (hub.speech_next().unwrap(), hub.speech_next().unwrap());
        assert_eq!(first["voice"], "pc:b", "two more were waiting");
        let before = second["voice"].clone();
        assert!(before.as_str().unwrap().starts_with("server:"));
        hub.lock().lines[0]["at"] = json!(now() - 500_000);
        assert!(hub.speech_next().is_none());
        let reward = json!({ "redemptionId": "r", "reward": { "title": "reroll voice" }, "user": { "id": "ana", "name": "ana", "login": "ana" } });
        for s in events::read("Twitch", "RewardRedemption", &reward, now()) { hub.signal(s); }
        say(&hub, "Twitch", "9", "ana", "otra");
        assert_ne!(hub.speech_next().unwrap()["voice"], before);
    }

    #[test]
    fn it_answers_like_speakerbot() {
        let hub = aloud(json!({ "aliases": [{ "name": "Jarvis", "voice": "server:mora" }], "block": ["feo"] }));
        let ask = |v: Value| crate::compat::handle(&hub, &v);
        assert_eq!(ask(json!({ "id": "1", "request": "Speak", "voice": "jarvis", "message": "hola feo" })), json!({ "id": "1", "status": "ok" }));
        ask(json!({ "command": "speak", "voice": "basic", "message": "nadie se llama así" }));
        assert_eq!(ask(json!({ "id": "2", "request": "Speak", "message": "hola feo", "badWordFilter": true }))["status"], "error");
        assert_eq!((ask(json!({ "id": "3", "request": "GetInfo" }))["result"]["apiVersion"].clone(), ask(json!({ "request": "Nope" }))["status"].clone()), (json!(2), json!("error")));
        let lines: Vec<Value> = std::iter::from_fn(|| hub.speech_next()).map(|l| l["voice"].clone()).collect();
        assert_eq!(lines, ["server:mora", "server:a"]);
        ask(json!({ "request": "Pause" }));
        ask(json!({ "request": "Speak", "message": "espera" }));
        assert!(hub.speech_paused() && hub.speech_next().is_none());
        ask(json!({ "request": "Mode", "mode": "command" }));
        assert_eq!(hub.speech_settings()["chat"], "command");
    }
}
