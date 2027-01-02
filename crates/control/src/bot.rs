//! The one connection to Streamer.bot. Docks and overlays never talk to it themselves, so a single
//! sign-in serves all of them and everything recovers together when Streamer.bot restarts.

use crate::events;
use crate::hub::Hub;
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, sleep_until, timeout};
use tokio_tungstenite::tungstenite::Message;

/// Any enabled action whose name starts like this is ours ("Kosmik Control v1" from the first setup too).
const ACTION: &str = "Kosmik Control";
pub const ACTION_VERSION: i64 = 4;
/// From this one on only extras are missing (pictures of people on Twitch, clips): nothing to insist on.
const GOOD_ENOUGH: i64 = 2;
/// The version of the action that learned an operation. "hello" is how its version is found out.
fn since(operation: &str) -> i64 {
    match operation { "hello" => 0, "read" | "apply" => 1, "people" => 3, "clip" => 4, _ => 2 }
}

pub enum Cmd {
    Action { payload: Value, reply: oneshot::Sender<Value> },
    Refresh,
    /// The address or password changed.
    Reconnect,
}

enum End {
    Lost,
    /// Streamer.bot wants a password for reading and none is saved.
    NeedsPassword,
    WrongPassword,
    Reconnect,
}

fn digest(text: String) -> String {
    BASE64.encode(Sha256::digest(text.as_bytes()))
}
pub fn proof(password: &str, salt: &str, challenge: &str) -> String {
    digest(digest(format!("{password}{salt}")) + challenge)
}

fn error(code: &str) -> Value {
    json!({ "error": code })
}

pub async fn run(hub: Arc<Hub>, mut rx: mpsc::UnboundedReceiver<Cmd>) {
    loop {
        let end = session(&hub, &mut rx).await;
        let (state, wait) = match end {
            End::Lost => ("offline", Duration::from_secs(4)),
            End::NeedsPassword => ("auth", Duration::from_secs(30)),
            // Repeating a wrong password helps nobody: wait for a new one.
            End::WrongPassword => ("denied", Duration::from_secs(86_400)),
            End::Reconnect => ("connecting", Duration::ZERO),
        };
        hub.bot_lost(state);
        let until = Instant::now() + wait;
        loop {
            tokio::select! {
                _ = sleep_until(until) => break,
                cmd = rx.recv() => match cmd {
                    Some(Cmd::Action { reply, .. }) => { let _ = reply.send(error("disconnected")); }
                    Some(_) => break,
                    None => return,
                }
            }
        }
    }
}

/// Without a reply for this long, the next request may go out.
const ANSWER: Duration = Duration::from_secs(12);

/// One request to our action. No sender: the version check this module makes for itself.
struct Job {
    payload: Value,
    reply: Option<oneshot::Sender<Value>>,
}

/// Requests run strictly one after another. Streamer.bot 1.0.7 mixes up the arguments of an action that is
/// started twice at once: one request then runs twice and the other never.
struct Session {
    out: Vec<Value>,
    action: Option<String>,
    version: i64,
    /// Somebody asked to look again: the version too.
    again: bool,
    queue: VecDeque<Job>,
    running: Option<(String, Instant, Job)>,
}

impl Session {
    fn ask(&mut self, request: &str, extra: Value) {
        let mut packet = json!({ "request": request, "id": request });
        if let (Some(p), Value::Object(e)) = (packet.as_object_mut(), extra) {
            p.extend(e);
        }
        self.out.push(packet);
    }

    /// Starts the next request once the previous one was answered or given up on.
    fn advance(&mut self) {
        while self.running.is_none() {
            let Some(mut job) = self.queue.pop_front() else { return };
            // Whoever asked stopped waiting: doing it late would be a surprise.
            if job.reply.as_ref().is_some_and(|r| r.is_closed()) {
                continue;
            }
            let op = job.payload["operation"].as_str().unwrap_or("");
            let refused = if self.action.is_none() {
                Some("no_action")
            } else if self.version == 0 && job.reply.is_some() {
                Some("silent_action")
            } else if self.version < since(op) {
                Some("old_action")
            } else {
                None
            };
            if let Some(code) = refused {
                job.finish(error(code));
                continue;
            }
            let id = uuid::Uuid::new_v4().to_string();
            job.payload["id"] = json!(id);
            job.payload["expires"] = json!(crate::now() + 15_000);
            let encoded = BASE64.encode(job.payload.to_string());
            self.ask("DoAction", json!({ "id": id, "action": { "id": self.action }, "args": { "kosmikControlV1": encoded } }));
            self.running = Some((id, Instant::now() + ANSWER, job));
        }
    }

    /// The request a reply belongs to. Late replies to abandoned requests match nothing.
    fn answered(&mut self, id: &str) -> Option<Job> {
        if self.running.as_ref().is_some_and(|(running, ..)| running == id) { self.running.take().map(|(_, _, job)| job) } else { None }
    }
}

fn hello() -> Job {
    Job { payload: json!({ "operation": "hello" }), reply: None }
}

impl Job {
    fn finish(self, result: Value) {
        if let Some(reply) = self.reply {
            let _ = reply.send(result);
        }
    }
}

/// A reply from our action, wherever this Streamer.bot version puts broadcast JSON.
fn action_reply(packet: &Value) -> Option<Value> {
    let parsed;
    let inner = &packet["data"]["data"];
    let inner = if let Some(text) = inner.as_str() {
        parsed = serde_json::from_str::<Value>(text).unwrap_or(Value::Null);
        &parsed
    } else {
        inner
    };
    [packet, &packet["data"], inner].into_iter().find(|p| p["kosmikControlV1"].is_string()).cloned()
}

async fn session(hub: &Arc<Hub>, rx: &mut mpsc::UnboundedReceiver<Cmd>) -> End {
    let password = crate::secrets::read(&hub.credential);
    let url = hub.bot_url();
    let Ok(Ok((ws, _))) = timeout(Duration::from_secs(5), tokio_tungstenite::connect_async(url)).await else {
        return End::Lost;
    };
    let (mut write, mut read) = ws.split();
    let mut s = Session { out: vec![], action: None, version: 0, again: false, queue: VecDeque::new(), running: None };
    let mut challenged = false;
    let mut online = false;
    let mut subscribed = Map::new();
    let handshake = Instant::now() + Duration::from_secs(10);
    let mut refresh = tokio::time::interval(Duration::from_secs(45));
    refresh.reset();

    loop {
        s.advance();
        for packet in std::mem::take(&mut s.out) {
            if write.send(Message::text(packet.to_string())).await.is_err() {
                return End::Lost;
            }
        }
        let give_up = s.running.as_ref().map(|(_, until, _)| *until);
        let packet = tokio::select! {
            _ = sleep_until(handshake), if !online => return End::Lost,
            _ = sleep_until(give_up.unwrap_or(handshake)), if give_up.is_some() => {
                if let Some((_, _, job)) = s.running.take() {
                    if job.reply.is_none() {
                        // Usually code that doesn't compile. Asked again with every refresh.
                        s.version = 0;
                        hub.action_missing("silent");
                    } else {
                        job.finish(error("no_reply"));
                        s.queue.push_front(hello());
                    }
                }
                continue
            }
            _ = refresh.tick(), if online => { inventory(&mut s, &subscribed); continue }
            cmd = rx.recv() => {
                match cmd {
                    Some(Cmd::Action { reply, .. }) if !online => { let _ = reply.send(error("disconnected")); }
                    Some(Cmd::Action { payload, reply }) => s.queue.push_back(Job { payload, reply: Some(reply) }),
                    Some(Cmd::Refresh) if online => { s.again = true; inventory(&mut s, &subscribed); emotes(&mut s, &subscribed); }
                    Some(Cmd::Refresh) => {}
                    Some(Cmd::Reconnect) | None => return End::Reconnect,
                }
                continue
            }
            message = read.next() => match message {
                Some(Ok(Message::Text(text))) => match serde_json::from_str::<Value>(&text) { Ok(v) => v, Err(_) => continue },
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return End::Lost,
                _ => continue,
            }
        };

        if let Some(reply) = action_reply(&packet) {
            let id = reply["kosmikControlV1"].as_str().unwrap_or("");
            match s.answered(id) {
                Some(job) if job.reply.is_none() => {
                    s.version = reply["result"]["version"].as_i64().unwrap_or(1);
                    hub.action_ready(s.version, reply["result"]["streaming"].as_bool());
                }
                Some(job) => job.finish(reply["result"].clone()),
                None => {}
            }
            continue;
        }
        if packet["event"].is_object() {
            let (source, kind) = (packet["event"]["source"].as_str().unwrap_or(""), packet["event"]["type"].as_str().unwrap_or(""));
            for signal in events::read(source, kind, &packet["data"], crate::now()) {
                if signal == events::Signal::Broadcasts {
                    s.ask("GetMonitoredYouTubeBroadcasts", json!({}));
                } else {
                    hub.signal(signal);
                }
            }
            continue;
        }

        let ok = packet["status"] == "ok";
        match packet["id"].as_str().unwrap_or("") {
            _ if packet["request"] == "Hello" => {
                let auth = &packet["authentication"];
                challenged = auth.is_object();
                hub.bot_info(&packet["info"]);
                match (&password, challenged) {
                    (Some(p), true) => {
                        let a = proof(p, auth["salt"].as_str().unwrap_or(""), auth["challenge"].as_str().unwrap_or(""));
                        s.ask("Authenticate", json!({ "authentication": a }));
                    }
                    _ => s.ask("GetEvents", json!({})),
                }
            }
            "Authenticate" if ok => s.ask("GetEvents", json!({})),
            "Authenticate" => return End::WrongPassword,
            "GetEvents" if ok => {
                subscribed = events::subscriptions(&packet["events"]);
                s.ask("Subscribe", json!({ "events": subscribed }));
            }
            "GetEvents" | "Subscribe" if !ok => return if challenged { End::NeedsPassword } else { End::Lost },
            "Subscribe" => {
                online = true;
                hub.bot_online(subscribed.keys().cloned().collect());
                inventory(&mut s, &subscribed);
                emotes(&mut s, &subscribed);
            }
            "GetBroadcaster" if ok => hub.accounts(&packet),
            "TwitchGetEmotes" if ok => hub.emotes("Twitch", &packet["emotes"]),
            "YouTubeGetEmotes" if ok => hub.emotes("YouTube", &packet["emotes"]),
            "GetMonitoredYouTubeBroadcasts" if ok => hub.broadcasts(&packet["broadcasts"]),
            "GetActions" => {
                let found: Vec<&str> = packet["actions"].as_array().into_iter().flatten()
                    .filter(|a| a["enabled"] != false && a["name"].as_str().is_some_and(|n| n.starts_with(ACTION)))
                    .filter_map(|a| a["id"].as_str()).collect();
                let state = match (ok, found.len()) { (false, _) => "denied", (_, 0) => "missing", (_, 1) => "ready", _ => "multiple" };
                let next = (state == "ready").then(|| found[0].to_string());
                if next.is_none() {
                    s.action = None;
                    s.version = 0;
                    hub.action_missing(state);
                } else {
                    // An outdated action is asked again on every refresh, so pasting new code is noticed by itself.
                    // A current one is left alone: every request shows up in Streamer.bot's action history.
                    let again = std::mem::take(&mut s.again);
                    if s.action == next && (s.version >= ACTION_VERSION || s.version >= GOOD_ENOUGH && !again) {
                        continue;
                    }
                    s.action = next;
                    s.queue.push_front(hello());
                }
            }
            id if !ok && packet["status"] == "error" => {
                if let Some(job) = s.answered(id) {
                    job.finish(error("rejected"));
                }
            }
            _ => {}
        }
    }
}

fn inventory(s: &mut Session, subscribed: &Map<String, Value>) {
    s.ask("GetBroadcaster", json!({}));
    if subscribed.contains_key("YouTube") {
        s.ask("GetMonitoredYouTubeBroadcasts", json!({}));
    }
    s.ask("GetActions", json!({}));
}
fn emotes(s: &mut Session, subscribed: &Map<String, Value>) {
    for source in ["Twitch", "YouTube"] {
        if subscribed.contains_key(source) {
            s.ask(&format!("{source}GetEmotes"), json!({}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_follows_the_streamer_bot_challenge() {
        let hash = |s: &str| BASE64.encode(Sha256::digest(s.as_bytes()));
        assert_eq!(proof("sample", "salt", "nonce"), hash(&(hash("samplesalt") + "nonce")));
    }

    #[test]
    fn requests_run_one_at_a_time_and_abandoned_ones_never_run() {
        let mut s = Session { out: vec![], action: Some("a".into()), version: 2, again: false, queue: VecDeque::new(), running: None };
        let mut waiting = vec![];
        for op in ["send", "ban", "raid"] {
            let (tx, rx) = oneshot::channel();
            s.queue.push_back(Job { payload: json!({ "operation": op }), reply: Some(tx) });
            waiting.push(rx);
        }
        s.advance();
        s.advance();
        assert_eq!(s.out.len(), 1);
        let first = s.running.as_ref().unwrap().0.clone();
        assert!(s.answered("someone else").is_none());
        drop(waiting.remove(1));
        s.answered(&first).unwrap().finish(json!({}));
        s.advance();
        assert_eq!((s.out.len(), s.running.as_ref().unwrap().2.payload["operation"].as_str()), (2, Some("raid")));
        s.version = 1;
        s.running = None;
        let (tx, mut rx) = oneshot::channel();
        s.queue.push_back(Job { payload: json!({ "operation": "send" }), reply: Some(tx) });
        s.advance();
        assert_eq!(rx.try_recv().unwrap()["error"], "old_action");
        // Nothing is known of the action yet: it is asked who it is.
        s.version = 0;
        s.queue.push_back(hello());
        s.advance();
        assert_eq!(s.running.take().map(|r| r.2.payload["operation"].clone()), Some(json!("hello")));
        // An action that only lacks the pictures does the rest.
        s.version = 2;
        for (op, refused) in [("people", true), ("send", false)] {
            let (tx, mut rx) = oneshot::channel();
            s.queue.push_back(Job { payload: json!({ "operation": op }), reply: Some(tx) });
            s.advance();
            assert_eq!(rx.try_recv().is_ok(), refused, "{op}");
        }
    }

    #[test]
    fn action_replies_are_found_in_every_known_envelope() {
        let r = json!({"kosmikControlV1":"id","result":{}});
        for packet in [r.clone(), json!({"data":r}), json!({"event":{},"data":{"data":r}}), json!({"event":{},"data":{"data":r.to_string()}})] {
            assert_eq!(action_reply(&packet), Some(r.clone()));
        }
        assert_eq!(action_reply(&json!({"data":{"data":"plain text"}})), None);
    }
}
