//! The Discord announcement: posts a card in a channel when the stream starts, keeps its viewers and
//! picture up to date, and closes it when the stream ends. Goes through a webhook: no bot, no login.

use crate::hub::{Hub, Reply};
use crate::{log, now};
use base64::Engine;
use kosmik_core::link::ObsLink;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

const API: &str = "https://discord.com/api/v10";
const MINUTE: i64 = 60_000;
/// Later than this after its moment nobody is told: turning it on in the middle of a stream must not ping everyone.
const LATE: i64 = 10 * MINUTE;
/// How long it waits for every platform to say it is live, and then for any.
const ALL_LIVE: i64 = 45_000;
const ANY_LIVE: i64 = 2 * MINUTE;
/// A cut shorter than this isn't the end, and a stream back within this is still the same one.
const CUT: i64 = 2 * MINUTE;
const SAME: i64 = 15 * MINUTE;
/// "Components V2", the kind of message this is made of.
const COMPONENTS: u32 = 1 << 15;
const PICTURE: &str = "stream.jpg";

#[derive(Default)]
struct Memory {
    /// The last edit, what it said, and when the next try may be.
    edited: i64,
    said: String,
    retry: i64,
    /// Not streaming since.
    gone: Option<i64>,
    picture: Option<Vec<u8>>,
    test: Option<String>,
    /// The cover of a game: what was asked for, and the address that works.
    art: Option<(String, String)>,
}

pub struct Announcer {
    hub: Arc<Hub>,
    obs: Arc<ObsLink>,
    http: reqwest::Client,
    api: String,
    credential: String,
    /// One thing at a time: two quick clicks must not post twice.
    turn: Mutex<Memory>,
}

#[derive(Debug, PartialEq)]
struct Fail {
    code: &'static str,
    /// When it makes sense to try again, in ms. None: not by itself.
    again: Option<i64>,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Live,
    Over,
    Test,
}

/// The id and token of a webhook address. Only Discord's own addresses: nothing is ever sent anywhere else.
fn hook(url: &str) -> Option<(String, String)> {
    let (host, path) = url.trim().strip_prefix("https://")?.split_once('/')?;
    if !["discord.com", "ptb.discord.com", "canary.discord.com", "discordapp.com"].contains(&host.to_ascii_lowercase().as_str()) {
        return None;
    }
    let path = path.split(['?', '#']).next()?.trim_end_matches('/');
    let mut rest = path.strip_prefix("api/")?.split('/').skip_while(|p| p.starts_with('v') && p[1..].chars().all(|c| c.is_ascii_digit()));
    let (kind, id, token) = (rest.next()?, rest.next()?, rest.next()?);
    let fine = kind == "webhooks" && !id.is_empty() && id.len() <= 25 && id.chars().all(|c| c.is_ascii_digit())
        && (20..=120).contains(&token.len()) && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && rest.next().is_none();
    fine.then(|| (id.into(), token.into()))
}

/// Text somebody else wrote, so that none of it turns into formatting.
fn plain(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if "\\*_~`|[]<>#".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
fn text(content: String) -> Value {
    json!({ "type": 10, "content": content })
}
fn word<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn and(names: &[&str], es: bool) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} {} {last}", rest.join(", "), if es { "y" } else { "and" }),
    }
}
fn lasted(ms: i64) -> String {
    let m = (ms / MINUTE).max(1);
    if m < 60 { format!("{m} min") } else { format!("{} h {} min", m / 60, m % 60) }
}

/// The message for what is on air. `picture`: a picture of the stream goes with it.
fn message(cfg: &Value, air: &Value, phase: Phase, picture: bool) -> Value {
    let es = cfg["lang"] == "es";
    let say = |a: &'static str, b: &'static str| if es { a } else { b };
    let platforms: Vec<&Value> = air["platforms"].as_array().into_iter().flatten().collect();
    let names: Vec<&str> = platforms.iter().map(|p| word(p, "name")).collect();
    let (name, title, game) = (word(air, "name"), word(air, "title"), word(air, "category"));
    let who = if name.is_empty() { say("El stream", "The stream").to_string() } else { plain(name) };
    let over = phase == Phase::Over;

    let own = word(cfg, "text").trim();
    let headline = if over || own.is_empty() {
        let usual = if over { say("{name} estuvo en vivo en {platforms}", "{name} was live on {platforms}") } else { say("¡{name} está en vivo en {platforms}!", "{name} is now LIVE on {platforms}!") };
        format!("**{}**", usual.replace("{name}", &who).replace("{platforms}", &and(&names, es)))
    } else {
        own.replace("{name}", &who).replace("{platforms}", &and(&names, es)).replace("{title}", &plain(title)).replace("{game}", &plain(game))
    };
    let mut head = vec![text(headline)];
    if !title.is_empty() {
        // Discord shows a link whose text has another address in it as plain code.
        let link = platforms.first().map(|p| word(p, "url")).filter(|_| !title.contains("://"));
        head.push(text(link.map_or(format!("## {}", plain(title)), |url| format!("## [{}]({url})", plain(title)))));
    }
    let line = word(cfg, "line").trim();
    if !line.is_empty() && !over {
        head.push(text(line.replace("{name}", &who).replace("{game}", &plain(game)).replace("{title}", &plain(title))));
    }
    // Text with a small picture at its side. Discord only takes one together with the other.
    let beside = |texts: Vec<Value>, url: &str| if url.starts_with("https://") { vec![json!({ "type": 9, "components": texts, "accessory": { "type": 11, "media": { "url": url } } })] } else { texts };
    let mut all = beside(head, word(air, "picture"));

    let viewers = |p: &Value| p["viewers"].as_i64().filter(|n| *n > 0 && cfg["viewers"] != false && !over);
    let total: i64 = platforms.iter().filter_map(|p| viewers(p)).sum();
    let mut about = vec![];
    if !game.is_empty() {
        about.push(format!("🎮 **{}**", plain(game)));
    }
    if over {
        about.push(format!("⏱️ {}", lasted(air["seen"].as_i64().unwrap_or(0) - air["start"].as_i64().unwrap_or(0))));
        if let Some(peak) = air["peak"].as_i64().filter(|n| *n > 0 && cfg["viewers"] != false) {
            about.push(format!("👥 {} **{peak}** {}", say("Hasta", "Up to"), say("mirando a la vez", "watching at once")));
        }
    } else if total > 0 {
        about.push(format!("👥 **{total}** {}", say("mirando en total", "watching in total")));
    }
    if !about.is_empty() {
        all.push(json!({ "type": 14 }));
        all.extend(beside(vec![text(about.join("\n"))], word(air, "art")));
    }
    if picture {
        all.push(json!({ "type": 12, "items": [{ "media": { "url": format!("attachment://{PICTURE}") } }] }));
    }
    if !platforms.is_empty() {
        all.push(json!({ "type": 14 }));
    }
    for p in &platforms {
        let (name, url) = (word(p, "name"), word(p, "url"));
        let mark = Some(word(&cfg["emoji"], name)).filter(|e| !e.is_empty()).unwrap_or(match name { "Twitch" => "🟣", "Kick" => "🟢", _ => "🔴" });
        let many = viewers(p).map_or(String::new(), |n| format!(" · 👥 **{n}** {}", say("mirando", "watching")));
        // The videos of a stream that ended are somewhere else, except on YouTube.
        let url = if over && name != "YouTube" { format!("{url}/videos") } else { url.into() };
        let label = if over { say("Volver a ver", "Watch again") } else { say("Mirar", "Watch") };
        all.push(json!({ "type": 9, "components": [text(format!("{mark} **{name}**{many}"))], "accessory": { "type": 2, "style": 5, "label": label, "url": url } }));
    }
    let start = air["start"].as_i64().unwrap_or(0) / 1000;
    all.push(text(match phase {
        Phase::Test => format!("-# {}", say("Esto es una prueba", "This is a test")),
        Phase::Live => format!("-# {} <t:{start}:f>", say("En vivo desde", "Live since")),
        Phase::Over => format!("-# <t:{start}:f>"),
    }));

    let usual = match names.first() { Some(&"Twitch") => 0x9146ff, Some(&"Kick") => 0x53fc18, _ => 0xff0033 };
    let color = u32::from_str_radix(word(cfg, "color").trim_start_matches('#'), 16).unwrap_or(usual);
    let mut components = vec![json!({ "type": 17, "accent_color": color, "components": all })];
    // Only what was chosen here can call people, whatever the title says.
    let mut call = json!({ "parse": [] });
    if phase != Phase::Test {
        let role = word(cfg, "role");
        let (mention, allowed) = match word(cfg, "mention") {
            "here" => ("@here".into(), json!({ "parse": ["everyone"] })),
            "everyone" => ("@everyone".into(), json!({ "parse": ["everyone"] })),
            "role" if !role.is_empty() => (format!("<@&{role}>"), json!({ "parse": [], "roles": [role] })),
            _ => (String::new(), call.clone()),
        };
        if !mention.is_empty() {
            components.insert(0, text(mention));
            call = allowed;
        }
    }
    json!({ "flags": COMPONENTS, "components": components, "allowed_mentions": call })
}

/// An example of everything that isn't known while nothing is on air.
fn sample(mut air: Value, es: bool) -> Value {
    for (k, v) in [("title", if es { "Ranked con amigos" } else { "Ranked with friends" }), ("category", "Minecraft")] {
        if air[k] == "" {
            air[k] = json!(v);
        }
    }
    if air["platforms"].as_array().is_none_or(Vec::is_empty) {
        air["platforms"] = json!([{ "name": "Twitch", "url": "https://www.twitch.tv" }, { "name": "YouTube", "url": "https://www.youtube.com" }]);
    }
    for (p, n) in air["platforms"].as_array_mut().into_iter().flatten().zip([93, 41, 58]) {
        if p["viewers"].as_i64().unwrap_or(0) == 0 {
            p["viewers"] = json!(n);
        }
    }
    if air["start"].is_null() {
        air["start"] = json!(now());
    }
    air
}

/// The message and its picture in one body, as Discord takes files.
fn multipart(message: &Value, picture: &[u8]) -> (String, Vec<u8>) {
    let edge = format!("kosmik-{}", uuid::Uuid::new_v4().simple());
    let mut body = format!("--{edge}\r\nContent-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n{message}\r\n--{edge}\r\nContent-Disposition: form-data; name=\"files[0]\"; filename=\"{PICTURE}\"\r\nContent-Type: image/jpeg\r\n\r\n").into_bytes();
    body.extend_from_slice(picture);
    body.extend_from_slice(format!("\r\n--{edge}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={edge}"), body)
}

impl Announcer {
    pub fn new(hub: Arc<Hub>, obs: Arc<ObsLink>, api: Option<String>) -> Arc<Announcer> {
        let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(20)).build().expect("http client");
        let credential = format!("{} (Discord)", hub.credential);
        Arc::new(Announcer { hub, obs, http, api: api.unwrap_or_else(|| API.into()), credential, turn: Mutex::default() })
    }

    fn hook(&self) -> Option<(String, String)> {
        crate::secrets::read(&self.credential).as_deref().and_then(hook)
    }

    /// One request to the webhook. `path` is what follows its address.
    async fn ask(&self, method: reqwest::Method, path: &str, message: Option<&Value>, picture: Option<&[u8]>) -> Result<Value, Fail> {
        let (id, token) = self.hook().ok_or(Fail { code: "no_hook", again: None })?;
        let mut req = self.http.request(method, format!("{}/webhooks/{id}/{token}{path}", self.api));
        if let Some(m) = message {
            req = match picture {
                Some(p) => { let (kind, body) = multipart(m, p); req.header("content-type", kind).body(body) }
                None => req.json(m),
            };
        }
        // The address is a secret: an error that names it is never written down.
        let res = req.send().await.map_err(|e| {
            // Cut in the middle, it may have arrived: posting again would call everybody twice.
            let again = e.is_connect().then_some(20_000);
            log::line(format!("[discord] {}", e.without_url()));
            Fail { code: "discord_offline", again }
        })?;
        let status = res.status().as_u16();
        let said = res.json::<Value>().await.unwrap_or(Value::Null);
        if (200..300).contains(&status) {
            return Ok(said);
        }
        log::line(format!("[discord] {status}: {}", said.to_string().chars().take(600).collect::<String>()));
        Err(match (status, said["code"].as_i64()) {
            (_, Some(10008)) => Fail { code: "message_gone", again: None },
            (401 | 403 | 404, _) => Fail { code: "hook_gone", again: None },
            (429, _) => Fail { code: "discord_busy", again: Some((said["retry_after"].as_f64().unwrap_or(5.0) * 1000.0) as i64 + 500) },
            (500.., _) => Fail { code: "discord_offline", again: None },
            _ => Fail { code: "discord_refused", again: None },
        })
    }

    /// What OBS is sending right now.
    pub async fn shot(&self) -> Option<Vec<u8>> {
        if !self.obs.client.connected() {
            return None;
        }
        let scene = self.obs.call("GetCurrentProgramScene", json!({})).await.ok()?;
        let scene = scene["sceneName"].as_str().or(scene["currentProgramSceneName"].as_str())?;
        let shot = self.obs.call("GetSourceScreenshot", json!({ "sourceName": scene, "imageFormat": "jpg", "imageWidth": 1280, "imageCompressionQuality": 85 })).await.ok()?;
        base64::engine::general_purpose::STANDARD.decode(shot["imageData"].as_str()?.split_once("base64,")?.1).ok().filter(|p| !p.is_empty())
    }

    /// The address of the game's cover, or nothing. Newer games only have one by their number.
    async fn cover(&self, m: &mut Memory, air: &Value) -> String {
        let (art, game) = (word(air, "art"), word(air, "category"));
        let key = format!("{art}\n{game}");
        if let Some((_, url)) = m.art.as_ref().filter(|a| a.0 == key) {
            return url.clone();
        }
        let number = !art.is_empty() && art.chars().all(|c| c.is_ascii_digit());
        let mut tries: Vec<String> = if number { vec![format!("{art}_IGDB"), art.into()] } else { vec![] };
        if !game.is_empty() {
            tries.push(game.into());
        }
        let mut found = if art.starts_with("https://") { art.to_string() } else { String::new() };
        for name in tries {
            if !found.is_empty() {
                break;
            }
            let Ok(mut url) = reqwest::Url::parse("https://static-cdn.jtvnw.net/ttv-boxart/") else { break };
            if let Ok(mut path) = url.path_segments_mut() {
                path.pop_if_empty().push(&format!("{name}-288x384.jpg"));
            }
            match self.http.head(url.clone()).send().await {
                Ok(r) if r.status().is_success() => found = url.into(),
                Ok(_) => {}
                // No internet: ask again next time.
                Err(_) => return String::new(),
            }
        }
        m.art = Some((key, found.clone()));
        found
    }

    /// What is on air, ready to be shown: with a cover that exists and a picture big enough.
    async fn dressed(&self, m: &mut Memory, mut air: Value) -> Value {
        air["art"] = json!(self.cover(m, &air).await);
        // YouTube gives a tiny one unless asked.
        if let Some((base, size)) = word(&air, "picture").to_string().split_once("=s") {
            air["picture"] = json!(format!("{base}=s240{}", size.trim_start_matches(|c: char| c.is_ascii_digit())));
        }
        air
    }

    async fn post(&self, m: &mut Memory, cfg: &Value, air: Value, quiet: bool) -> Result<(), Fail> {
        let mut cfg = cfg.clone();
        if quiet {
            cfg["mention"] = json!("none");
        }
        let air = self.dressed(m, air).await;
        m.picture = if cfg["picture"] == true { self.shot().await } else { None };
        let sent = self.ask(reqwest::Method::POST, "?wait=true&with_components=true", Some(&message(&cfg, &air, Phase::Live, m.picture.is_some())), m.picture.as_deref()).await?;
        self.keep(m, &air, word(&sent, "id"), false, 0);
        log::line("[discord] the stream was announced");
        Ok(())
    }
    /// Remembers it, also on disk.
    fn keep(&self, m: &mut Memory, air: &Value, id: &str, over: bool, peak: i64) {
        let t = now();
        m.edited = t;
        m.said = said(air);
        let mut v = air.clone();
        for (k, x) in [("id", json!(id)), ("seen", json!(if over { air["seen"].as_i64().unwrap_or(t) } else { t })), ("over", json!(over)), ("peak", json!(peak.max(watching(air))))] {
            v[k] = x;
        }
        self.hub.keep_announced(v);
        self.hub.announcing(json!({ "posted": !over && !id.is_empty(), "at": t, "error": null, "due": null }));
    }

    async fn edit(&self, m: &mut Memory, cfg: &Value, was: &Value, air: Value) -> Result<(), Fail> {
        let air = self.dressed(m, air).await;
        if cfg["picture"] == true {
            // Without a new one (OBS didn't answer) the last one stays.
            if let Some(p) = self.shot().await { m.picture = Some(p) }
        } else {
            m.picture = None;
        }
        self.change(word(was, "id"), message(cfg, &air, Phase::Live, m.picture.is_some()), m.picture.as_deref()).await?;
        self.keep(m, &air, word(was, "id"), false, was["peak"].as_i64().unwrap_or(0));
        Ok(())
    }
    async fn change(&self, id: &str, mut message: Value, picture: Option<&[u8]>) -> Result<Value, Fail> {
        // Files that aren't in this list are taken away: the picture from before.
        message["attachments"] = if picture.is_some() { json!([{ "id": 0, "filename": PICTURE }]) } else { json!([]) };
        self.ask(reqwest::Method::PATCH, &format!("/messages/{id}?with_components=true"), Some(&message), picture).await
    }

    /// The stream ended: the message says how it went, or goes away.
    async fn close(&self, m: &mut Memory, cfg: &Value, was: &Value) -> Result<(), Fail> {
        let id = word(was, "id");
        let gone = cfg["end"] == "delete";
        if gone {
            self.ask(reqwest::Method::DELETE, &format!("/messages/{id}"), None, None).await?;
        } else {
            self.change(id, message(cfg, was, Phase::Over, m.picture.is_some()), m.picture.as_deref()).await?;
        }
        self.keep(m, was, if gone { "" } else { id }, true, was["peak"].as_i64().unwrap_or(0));
        m.picture = None;
        m.gone = None;
        Ok(())
    }

    fn failed(&self, m: &mut Memory, was: &Value, start: Option<i64>, e: Fail) {
        m.retry = now() + e.again.unwrap_or(5 * MINUTE);
        self.hub.announcing(json!({ "error": e.code }));
        if e.code == "message_gone" {
            // Somebody deleted it in Discord: that was an answer. It doesn't come back in this stream.
            let mut v = was.clone();
            v["id"] = json!("");
            v["over"] = json!(true);
            v["start"] = json!(start.or(was["start"].as_i64()));
            self.hub.keep_announced(v);
            self.hub.announcing(json!({ "posted": false }));
        } else if start.is_none() && ["hook_gone", "no_hook", "discord_refused"].contains(&e.code) {
            // Nothing will close it any more.
            self.hub.keep_announced(json!({ "over": true }));
        }
    }

    /// Every second: is there anything to say?
    async fn step(&self, t: i64) {
        let mut m = self.turn.lock().await;
        let (cfg, was, air) = self.hub.on_air();
        let active = was["over"] == false && was["id"] != "";
        let since = t - was["seen"].as_i64().unwrap_or(0);
        let waiting = t < m.retry;
        let Some(start) = air["start"].as_i64() else {
            self.hub.announcing(json!({ "due": null, "posted": active }));
            if active {
                let gone = *m.gone.get_or_insert(t);
                if t - gone >= CUT && !waiting && let Err(e) = self.close(&mut m, &cfg, &was).await {
                    self.failed(&mut m, &was, None, e);
                }
            }
            return;
        };
        m.gone = None;
        // The start can move a little when it is read back from OBS.
        let same = (start - was["start"].as_i64().unwrap_or(0)).abs() < 2 * MINUTE;
        let back = !same && since < SAME;
        if active && !same && !back {
            // One from another day that nobody closed.
            if !waiting && let Err(e) = self.close(&mut m, &cfg, &was).await {
                self.failed(&mut m, &was, None, e);
            }
            return;
        }
        if was["id"] != "" && (same || back) {
            let mut air = on_it(&was, air);
            air["start"] = was["start"].clone();
            let every = cfg["every"].as_i64().unwrap_or(5) * MINUTE;
            let news = said(&air) != m.said && t - m.edited >= 15_000;
            self.hub.announcing(json!({ "due": null, "posted": true }));
            if !waiting && (!active || news || t - m.edited >= every) && let Err(e) = self.edit(&mut m, &cfg, &was, air).await {
                self.failed(&mut m, &was, Some(start), e);
            }
            return;
        }
        let due = start + cfg["delay"].as_i64().unwrap_or(1) * MINUTE;
        if same || cfg["on"] != true || t > due + LATE || self.hook().is_none() {
            self.hub.announcing(json!({ "due": null, "posted": false }));
            return;
        }
        self.hub.announcing(json!({ "due": due, "posted": false }));
        if t < due || waiting {
            return;
        }
        let Some(air) = ready(air, t - due) else { return };
        // Back after its message was deleted: it is posted again, but nobody is called twice.
        if let Err(e) = self.post(&mut m, &cfg, air, back).await {
            if e.again.is_none() {
                // It may have arrived, or never will: told once, not repeated.
                self.hub.keep_announced(json!({ "id": "", "start": start, "over": true }));
                self.hub.announcing(json!({ "due": null }));
            }
            self.failed(&mut m, &was, Some(start), e);
        }
    }

    pub async fn run(self: Arc<Self>) {
        self.hub.announcing(json!({ "hook": self.hook().map(|_| "") }));
        // The name of the webhook, for the page. Not knowing it changes nothing.
        if self.hook().is_some() && let Ok(found) = self.ask(reqwest::Method::GET, "", None, None).await {
            self.hub.announcing(json!({ "hook": found["name"].as_str().unwrap_or("") }));
        }
        let mut every = tokio::time::interval(Duration::from_secs(1));
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            every.tick().await;
            self.step(now()).await;
        }
    }

    /// The message as it would be now, for the page to draw.
    pub async fn preview(&self) -> Value {
        let (cfg, _, air) = self.hub.on_air();
        let mut m = self.turn.lock().await;
        let air = self.dressed(&mut m, sample(air, cfg["lang"] == "es")).await;
        message(&cfg, &air, Phase::Live, cfg["picture"] == true)
    }

    pub async fn act(&self, body: &Value) -> Reply {
        let mut m = self.turn.lock().await;
        let (cfg, was, air) = self.hub.on_air();
        let active = was["over"] == false && was["id"] != "";
        let done = match word(body, "do") {
            "hook" => {
                let url = word(body, "url");
                let (id, token) = hook(url).ok_or((400, "bad_hook"))?;
                let found = self.http.get(format!("{}/webhooks/{id}/{token}", self.api)).send().await.map_err(|_| (502, "discord_offline"))?;
                if !found.status().is_success() {
                    return Err((400, if found.status().is_server_error() { "discord_offline" } else { "hook_gone" }));
                }
                let found = found.json::<Value>().await.unwrap_or(Value::Null);
                if !crate::secrets::write(&self.credential, url.trim()) {
                    return Err((500, "not_saved"));
                }
                // Messages of another webhook can't be changed with this one.
                if active {
                    self.hub.keep_announced(json!({ "id": "", "over": true }));
                }
                m.test = None;
                m.retry = 0;
                self.hub.announcing(json!({ "hook": word(&found, "name"), "error": null, "test": false }));
                Ok(())
            }
            "forget" => {
                crate::secrets::forget(&self.credential);
                if active {
                    self.hub.keep_announced(json!({ "id": "", "over": true }));
                }
                m.test = None;
                self.hub.announcing(json!({ "hook": null, "error": null, "test": false, "due": null, "posted": false }));
                Ok(())
            }
            "test" => {
                let air = self.dressed(&mut m, sample(air, cfg["lang"] == "es")).await;
                let picture = if cfg["picture"] == true { self.shot().await } else { None };
                match self.ask(reqwest::Method::POST, "?wait=true&with_components=true", Some(&message(&cfg, &air, Phase::Test, picture.is_some())), picture.as_deref()).await {
                    Ok(sent) => {
                        m.test = Some(word(&sent, "id").into());
                        self.hub.announcing(json!({ "test": true, "error": null }));
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            "untest" => {
                let id = m.test.take().ok_or((404, "gone"))?;
                self.hub.announcing(json!({ "test": false }));
                match self.ask(reqwest::Method::DELETE, &format!("/messages/{id}"), None, None).await {
                    Err(e) if e.code != "message_gone" => Err(e),
                    _ => Ok(()),
                }
            }
            "now" => {
                let Some(start) = air["start"].as_i64() else { return Err((409, "not_live")) };
                if active || was["id"] != "" && (start - was["start"].as_i64().unwrap_or(0)).abs() < 2 * MINUTE {
                    let mut air = on_it(&was, air);
                    air["start"] = was["start"].clone();
                    self.edit(&mut m, &cfg, &was, air).await
                } else {
                    let air = ready(air, ANY_LIVE).ok_or((409, "no_channels"))?;
                    // Asked for on purpose, so people are called even if it was posted or skipped before.
                    self.post(&mut m, &cfg, air, false).await.inspect_err(|_| self.hub.keep_announced(json!({ "id": "", "start": start, "over": true })))
                }
            }
            "skip" => {
                let Some(start) = air["start"].as_i64() else { return Err((409, "not_live")) };
                self.hub.keep_announced(json!({ "id": "", "start": start, "seen": 0, "over": true }));
                self.hub.announcing(json!({ "due": null, "error": null }));
                Ok(())
            }
            _ => return Err((400, "invalid")),
        };
        done.map(|()| json!({ "ok": true })).map_err(|e| {
            if e.code == "message_gone" {
                self.failed(&mut m, &was, None, Fail { ..e });
                return (409, "message_gone");
            }
            (502, e.code)
        })
    }
}

/// What a message says besides its numbers: when this changes, it is edited right away.
fn said(air: &Value) -> String {
    let platforms: Vec<&str> = air["platforms"].as_array().into_iter().flatten().map(|p| word(p, "url")).collect();
    json!([air["title"], air["category"], platforms]).to_string()
}
fn watching(air: &Value) -> i64 {
    air["platforms"].as_array().into_iter().flatten().filter_map(|p| p["viewers"].as_i64()).sum()
}

/// Where it is live: only once every connected platform says so, or after waiting long enough.
fn ready(mut air: Value, waited: i64) -> Option<Value> {
    let all = air["platforms"].as_array()?.clone();
    let live: Vec<Value> = all.iter().filter(|p| p["live"] == true).cloned().collect();
    let connected: Vec<Value> = all.into_iter().filter(|p| p["connected"] == true || p["live"] == true).collect();
    let chosen = if !live.is_empty() && (live.len() == connected.len() || waited >= ALL_LIVE) { live } else if waited >= ANY_LIVE { connected } else { return None };
    if chosen.is_empty() {
        return None;
    }
    air["platforms"] = json!(chosen);
    Some(air)
}

/// A message that is already out keeps the platforms it had, even if nobody is known to be watching, and gains new ones.
fn on_it(was: &Value, mut air: Value) -> Value {
    let had = |name: &Value| was["platforms"].as_array().is_some_and(|l| l.iter().any(|p| p["name"] == *name));
    let mut next: Vec<Value> = air["platforms"].as_array().into_iter().flatten().filter(|p| p["live"] == true || had(&p["name"])).cloned().collect();
    // Nothing is known without Streamer.bot: what was said stays.
    if next.is_empty() {
        next = was["platforms"].as_array().cloned().unwrap_or_default();
    }
    air["platforms"] = json!(next);
    for k in ["name", "picture", "title", "category"] {
        if air[k] == "" {
            air[k] = was[k].clone();
        }
    }
    air
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Signal;
    use crate::store::Store;
    use axum::Router;
    use axum::body::Bytes;
    use axum::http::{Method, StatusCode, Uri};
    use kosmik_core::fake_obs::{FakeObs, item};
    use std::sync::Mutex as Plain;

    const HOOK: &str = "https://discord.com/api/webhooks/123456/abcdefghijklmnopqrstuvwxyz_-0123";

    #[test]
    fn only_addresses_of_discord_are_taken() {
        let good = Some(("123456".to_string(), "abcdefghijklmnopqrstuvwxyz_-0123".to_string()));
        for url in [HOOK.to_string(), format!(" {HOOK}/?wait=true "), HOOK.replace("discord.com/api", "canary.discord.com/api/v10")] {
            assert_eq!(hook(&url), good, "{url}");
        }
        for url in ["", "https://evil.example/api/webhooks/1/abcdefghijklmnopqrstuvwxyz", "http://discord.com/api/webhooks/1/abcdefghijklmnopqrstuvwxyz", "https://discord.com@evil.example/api/webhooks/1/abcdefghijklmnopqrstuvwxyz",
            "https://discord.com/api/webhooks/1/short", "https://discord.com/api/webhooks/1/abcdefghijklmnopqrstuvwxyz/messages/2", "https://discord.com/api/webhooks/1/../../users/abcdefghijklmnop"] {
            assert_eq!(hook(url), None, "{url}");
        }
    }

    fn air() -> Value {
        json!({ "start": 1_000_000, "name": "ana_92", "title": "Ranked [ES] @everyone", "category": "Minecraft", "picture": "https://p.example/a.png", "art": "", "platforms": [
            { "name": "Twitch", "url": "https://www.twitch.tv/ana", "viewers": 7 }, { "name": "YouTube", "url": "https://www.youtube.com/watch?v=x", "viewers": null }] })
    }

    #[test]
    fn the_card_links_every_platform_and_only_calls_who_was_chosen() {
        let m = message(&json!({ "lang": "es", "mention": "none" }), &air(), Phase::Live, true);
        let all = m["components"][0]["components"].as_array().unwrap();
        assert_eq!(all[0]["components"][0]["content"], "**¡ana\\_92 está en vivo en Twitch y YouTube!**");
        assert_eq!(all[0]["components"][1]["content"], "## [Ranked \\[ES\\] @everyone](https://www.twitch.tv/ana)");
        assert_eq!(all[0]["accessory"]["media"]["url"], "https://p.example/a.png");
        // Without a cover it is only text: Discord takes no side without a picture.
        assert_eq!(all[2], json!({ "type": 10, "content": "🎮 **Minecraft**\n👥 **7** mirando en total" }));
        assert_eq!(all[3]["items"][0]["media"]["url"], "attachment://stream.jpg");
        assert_eq!((&all[5]["components"][0]["content"], &all[6]["components"][0]["content"]), (&json!("🟣 **Twitch** · 👥 **7** mirando"), &json!("🔴 **YouTube**")));
        assert_eq!(all[6]["accessory"], json!({ "type": 2, "style": 5, "label": "Mirar", "url": "https://www.youtube.com/watch?v=x" }));
        assert_eq!((&m["flags"], &m["allowed_mentions"], m["components"].as_array().unwrap().len()), (&json!(32768), &json!({ "parse": [] }), 1));

        let cfg = json!({ "lang": "en", "mention": "role", "role": "42", "text": "{name} plays {game}", "viewers": false });
        let m = message(&cfg, &air(), Phase::Live, false);
        assert_eq!((&m["components"][0]["content"], &m["allowed_mentions"]), (&json!("<@&42>"), &json!({ "parse": [], "roles": ["42"] })));
        assert!(m.to_string().contains("ana\\\\_92 plays Minecraft") && !m.to_string().contains("👥"));
        // A test never calls anyone.
        assert_eq!(message(&cfg, &air(), Phase::Test, false)["allowed_mentions"], json!({ "parse": [] }));

        let mut done = air();
        done["seen"] = json!(1_000_000 + 192 * MINUTE);
        done["peak"] = json!(120);
        let m = message(&json!({ "lang": "en" }), &done, Phase::Over, false).to_string();
        assert!(m.contains("was live on Twitch and YouTube") && m.contains("3 h 12 min") && m.contains("**120** watching at once") && m.contains("https://www.twitch.tv/ana/videos") && m.contains("watch?v=x\""), "{m}");
    }

    #[test]
    fn it_waits_for_every_platform_but_not_for_ever() {
        let air = |live: [bool; 2], on: [bool; 2]| json!({ "platforms": [{ "name": "Twitch", "live": live[0], "connected": on[0] }, { "name": "Kick", "live": live[1], "connected": on[1] }] });
        let names = |a: Value, waited| ready(a, waited).map(|a| a["platforms"].as_array().unwrap().iter().map(|p| word(p, "name").to_string()).collect::<Vec<_>>().join(","));
        assert_eq!(names(air([true, true], [true, true]), 0).as_deref(), Some("Twitch,Kick"));
        assert_eq!(names(air([true, false], [true, true]), 0), None);
        assert_eq!(names(air([true, false], [true, true]), ALL_LIVE).as_deref(), Some("Twitch"));
        assert_eq!(names(air([true, false], [true, false]), 0).as_deref(), Some("Twitch"));
        assert_eq!(names(air([false, false], [true, false]), ANY_LIVE - 1), None);
        assert_eq!(names(air([false, false], [true, false]), ANY_LIVE).as_deref(), Some("Twitch"));
        assert_eq!(names(air([false, false], [false, false]), ANY_LIVE * 9), None);
    }

    struct Fake { announcer: Arc<Announcer>, hub: Arc<Hub>, seen: Arc<Plain<Vec<(String, String)>>>, answer: Arc<Plain<(u16, Value)>>, _obs: FakeObs, _dir: tempfile::TempDir }
    impl Drop for Fake {
        fn drop(&mut self) { crate::secrets::forget(&self.announcer.credential); }
    }
    impl Fake {
        async fn new(settings: Value) -> Fake {
            let dir = tempfile::tempdir().unwrap();
            let (hub, _) = Hub::new(Store::load(dir.path()), format!("Kosmik Control test {}", dir.path().display()), None);
            hub.accounts(&json!({ "platforms": { "twitch": { "broadcastUser": "ana", "broadcastUserName": "Ana", "broadcastUserId": "1" } }, "connected": ["twitch"] }));
            hub.signal(Signal::Info("Twitch".into(), json!({ "title": "Hola", "category": "" })));
            hub.patch(&json!({ "announce": settings })).unwrap();
            let obs = FakeObs::start("", vec![("Live", vec![item(1, "Camera", 0.0, 0.0)])]).await;
            let link = ObsLink::start(dir.path(), Some(obs.url.clone()), None, Arc::new(|| None));
            link.ready().await.unwrap();
            let (seen, answer) = (Arc::new(Plain::new(vec![])), Arc::new(Plain::new((200, json!({ "id": "900", "name": "Streams" })))));
            let (log, reply) = (seen.clone(), answer.clone());
            let web = Router::new().fallback(move |method: Method, uri: Uri, body: Bytes| {
                log.lock().unwrap().push((format!("{method} {}", uri.to_string().replace("/webhooks/123456/abcdefghijklmnopqrstuvwxyz_-0123", "")), String::from_utf8_lossy(&body).into_owned()));
                let (code, v) = reply.lock().unwrap().clone();
                async move { (StatusCode::from_u16(code).unwrap(), axum::Json(v)) }
            });
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let api = format!("http://{}", listener.local_addr().unwrap());
            tokio::spawn(async move { axum::serve(listener, web).await.unwrap() });
            let announcer = Announcer::new(hub.clone(), link, Some(api));
            announcer.act(&json!({ "do": "hook", "url": HOOK })).await.unwrap();
            let f = Fake { announcer, hub, seen, answer, _obs: obs, _dir: dir };
            f.took();
            f
        }
        /// What Discord was asked since the last look.
        fn took(&self) -> Vec<String> { std::mem::take(&mut *self.seen.lock().unwrap()).into_iter().map(|(m, _)| m).collect() }
        fn live(&self) -> Value { serde_json::from_str::<Value>(&self.hub.join().0).unwrap()["live"]["announce"].clone() }
        fn stream(&self, on: bool) {
            self.hub.signal(Signal::Streaming(on));
            self.hub.signal(Signal::Platform("Twitch".into(), json!({ "live": on, "viewers": if on { json!(5) } else { Value::Null } })));
        }
    }

    #[tokio::test]
    async fn a_stream_is_announced_once_kept_up_to_date_and_closed() {
        let f = Fake::new(json!({ "on": true, "delay": 1, "every": 5, "mention": "everyone" })).await;
        f.stream(true);
        let t = now();
        f.announcer.step(t).await;
        assert!(f.took().is_empty() && f.live()["due"].as_i64() > Some(t));
        f.announcer.step(t + MINUTE + 1000).await;
        {
            let seen = f.seen.lock().unwrap();
            assert_eq!((seen.len(), seen[0].0.as_str()), (1, "POST ?wait=true&with_components=true"));
            assert!(seen[0].1.contains("filename=\"stream.jpg\"") && seen[0].1.contains("Live@1280") && seen[0].1.contains("@everyone") && seen[0].1.contains("twitch.tv/ana"), "{}", seen[0].1);
        }
        f.took();
        for s in [62, 70, 100, 200] {
            f.announcer.step(t + s * 1000).await;
        }
        assert!(f.took().is_empty() && f.live()["posted"] == true);
        f.announcer.step(t + 7 * MINUTE).await;
        assert!(f.seen.lock().unwrap()[0].1.contains("\"attachments\":[{\"id\":0,\"filename\":\"stream.jpg\"}]"));
        assert_eq!(f.took(), ["PATCH /messages/900?with_components=true"]);
        // A new title doesn't wait for its turn.
        f.hub.signal(Signal::Info("Twitch".into(), json!({ "title": "Otra cosa", "category": "" })));
        f.announcer.step(now() + 16_000).await;
        assert!(f.seen.lock().unwrap()[0].1.contains("Otra cosa"));
        f.took();
        // A short cut isn't the end.
        f.stream(false);
        f.announcer.step(t + 10 * MINUTE).await;
        f.announcer.step(t + 11 * MINUTE).await;
        assert!(f.took().is_empty());
        f.announcer.step(t + 12 * MINUTE + 1000).await;
        let last = f.seen.lock().unwrap()[0].1.clone();
        assert!(last.contains("was live on Twitch") && last.contains("**5** watching at once"), "{last}");
        assert_eq!((f.took(), &f.live()["posted"]), (vec!["PATCH /messages/900?with_components=true".to_string()], &json!(false)));
        f.announcer.step(t + 13 * MINUTE).await;
        assert!(f.took().is_empty());
    }

    #[tokio::test]
    async fn nobody_is_called_twice_or_late_or_when_told_not_to() {
        let f = Fake::new(json!({ "on": true, "delay": 0, "picture": false })).await;
        f.stream(true);
        let t = now();
        f.announcer.act(&json!({ "do": "skip" })).await.unwrap();
        f.announcer.step(t + MINUTE).await;
        assert!(f.took().is_empty(), "skipped");

        let f = Fake::new(json!({ "on": true, "delay": 0, "picture": false })).await;
        f.stream(true);
        f.announcer.step(now() + 11 * MINUTE).await;
        assert!(f.took().is_empty(), "turned on in the middle of a stream");
        // A failure may still have arrived: it is told and not repeated.
        *f.answer.lock().unwrap() = (502, json!({}));
        f.announcer.step(now()).await;
        f.announcer.step(now() + 9 * MINUTE).await;
        assert_eq!((f.took().len(), &f.live()["error"]), (1, &json!("discord_offline")));
        // By hand it goes, and somebody deletes it in Discord: it stays away.
        *f.answer.lock().unwrap() = (200, json!({ "id": "901" }));
        f.announcer.act(&json!({ "do": "now" })).await.unwrap();
        *f.answer.lock().unwrap() = (404, json!({ "code": 10008 }));
        f.announcer.step(now() + 6 * MINUTE).await;
        f.announcer.step(now() + 7 * MINUTE).await;
        assert_eq!((f.took(), &f.live()["posted"]), (vec!["POST ?wait=true&with_components=true".to_string(), "PATCH /messages/901?with_components=true".into()], &json!(false)));
    }

    #[tokio::test]
    async fn a_private_youtube_stream_is_left_out() {
        let f = Fake::new(json!({})).await;
        f.hub.accounts(&json!({ "platforms": { "youtube": { "broadcastUserName": "Ana", "broadcastUserId": "UC1" } }, "connected": ["youtube"] }));
        let youtube = || f.hub.on_air().2["platforms"].as_array().unwrap().iter().find(|p| p["name"] == "YouTube").map(|p| word(p, "url").to_string());
        assert_eq!(youtube().as_deref(), Some("https://www.youtube.com/channel/UC1/live"));
        f.hub.broadcasts(&json!([{ "id": "v1", "title": "x", "privacy": "public", "status": "live" }]));
        assert_eq!(youtube().as_deref(), Some("https://www.youtube.com/watch?v=v1"));
        f.hub.broadcasts(&json!([{ "id": "v1", "title": "x", "privacy": "unlisted", "status": "live" }]));
        assert_eq!(youtube(), None);
    }
}
