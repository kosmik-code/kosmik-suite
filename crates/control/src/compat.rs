//! Answers like Speaker.bot, so what already talks to it (Streamer.bot, Stream Deck buttons, other bots)
//! keeps working with the suite in its place. And brings its settings over.

use crate::hub::{Hub, Reply};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};

/// Fixed in Speaker.bot too.
const UDP_PORT: u16 = 6669;

/// One request in either of its two forms: `{"request":"Speak"}` by WebSocket, `{"command":"speak"}` by UDP.
pub fn handle(hub: &Hub, asked: &Value) -> Value {
    let word = |k: &str| asked[k].as_str().unwrap_or("").to_lowercase();
    let what = if asked["request"].is_string() { word("request") } else { word("command") };
    let act = |body: Value| hub.speech(&body).is_ok();
    let set = |patch: Value| hub.patch(&json!({ "speech": patch })).is_ok();
    let mut result = Value::Null;
    let fine = match what.as_str() {
        "speak" => {
            let name = word("voice");
            let cfg = hub.speech_settings();
            let voice = cfg["aliases"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| n.to_lowercase() == name)).and_then(|a| a["voice"].as_str());
            hub.say(asked["message"].as_str().unwrap_or(""), voice, asked["badWordFilter"] == true).is_ok()
        }
        "stop" => act(json!({ "do": "skip" })),
        "pause" => act(json!({ "do": "pause", "on": true })),
        "resume" => act(json!({ "do": "pause", "on": false })),
        "clear" => act(json!({ "do": "clear" })),
        "enable" | "on" => act(json!({ "do": "mute", "on": false })),
        "disable" | "off" => act(json!({ "do": "mute", "on": true })),
        "events" => set(json!({ "events": { "on": word("state") == "on" } })),
        "mode" if ["all", "command"].contains(&word("mode").as_str()) => set(json!({ "chat": word("mode") })),
        "getinfo" => {
            result = json!({ "instanceId": "kosmik-suite", "name": "Kosmik Suite", "version": crate::VERSION, "os": std::env::consts::OS, "apiVersion": 2 });
            true
        }
        // Nobody is told about each line, but asking isn't an error.
        "subscribe" | "unsubscribe" => true,
        _ => false,
    };
    let mut answer = json!({ "id": asked["id"], "status": if fine { "ok" } else { "error" } });
    if !result.is_null() {
        answer["result"] = result;
    }
    answer
}

/// Listens while reading aloud is on, and steps aside for the real one.
pub async fn run(hub: Arc<Hub>) {
    let wanted = |hub: &Hub| {
        let cfg = hub.speech_settings();
        (cfg["on"] == true && cfg["compat"]["on"] == true).then(|| cfg["compat"]["port"].as_u64().unwrap_or(7680) as u16)
    };
    let mut told = false;
    loop {
        let Some(port) = wanted(&hub) else {
            hub.speech_compat(Value::Null);
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        };
        let socket = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
            Ok(l) => l,
            Err(e) => {
                if !std::mem::replace(&mut told, true) {
                    crate::log::line(format!("[speech] port {port} is taken, probably by Speaker.bot: {e}"));
                }
                hub.speech_compat(json!("busy"));
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            }
        };
        told = false;
        crate::log::line(format!("[speech] answering in Speaker.bot's place on port {port}"));
        hub.speech_compat(json!("on"));
        let datagrams = async {
            let Ok(udp) = tokio::net::UdpSocket::bind(("127.0.0.1", UDP_PORT)).await else { return std::future::pending().await };
            let mut buffer = vec![0u8; 16 * 1024];
            loop {
                // Windows reports the other side hanging up as an error of the next read.
                let Ok((n, _)) = udp.recv_from(&mut buffer).await else { tokio::time::sleep(Duration::from_millis(100)).await; continue };
                if let Ok(v) = serde_json::from_slice::<Value>(&buffer[..n]) { handle(&hub, &v); }
            }
        };
        let connections = async {
            let mut open = tokio::task::JoinSet::new();
            loop {
                let Ok((stream, _)) = socket.accept().await else { tokio::time::sleep(Duration::from_millis(100)).await; continue };
                while open.try_join_next().is_some() {}
                if open.len() < 32 {
                    open.spawn(serve(hub.clone(), stream));
                }
            }
        };
        let changed = async { while wanted(&hub) == Some(port) { tokio::time::sleep(Duration::from_millis(500)).await } };
        tokio::select! { _ = datagrams => {}, _ = connections => {}, _ = changed => {} }
    }
}

async fn serve(hub: Arc<Hub>, stream: tokio::net::TcpStream) {
    // Browsers always say which page is asking. No page has any business here.
    #[allow(clippy::result_large_err)]
    let guard = |r: &Request, answer: Response| {
        if r.headers().contains_key("origin") {
            let mut no = ErrorResponse::new(None);
            *no.status_mut() = tokio_tungstenite::tungstenite::http::StatusCode::FORBIDDEN;
            return Err(no);
        }
        Ok(answer)
    };
    let Ok(Ok(mut ws)) = tokio::time::timeout(Duration::from_secs(5), tokio_tungstenite::accept_hdr_async(stream, guard)).await else { return };
    while let Some(Ok(m)) = ws.next().await {
        let Message::Text(t) = m else { continue };
        let answer = serde_json::from_str::<Value>(&t).map_or_else(|_| json!({ "id": null, "status": "error" }), |v| handle(&hub, &v));
        if ws.send(Message::text(answer.to_string())).await.is_err() {
            return;
        }
    }
}

// ---------- its settings ----------

fn read(folder: &Path, name: &str) -> Value {
    std::fs::read_to_string(folder.join("data").join(name)).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null)
}

/// Our name for one of its voices. Its Windows voices can also be a bridge to the same server: "VoiceLab Ana" is "Ana" there.
fn ours(name: &str, pc: &[String], server: &[String]) -> String {
    if let Some(v) = pc.iter().find(|v| v.eq_ignore_ascii_case(name)) {
        return format!("pc:{v}");
    }
    let low = name.to_lowercase();
    server.iter().filter(|v| low == v.to_lowercase() || low.ends_with(&format!(" {}", v.to_lowercase()))).max_by_key(|v| v.len()).map(|v| format!("server:{v}")).unwrap_or_default()
}

fn translate(settings: &Value, aliases: &Value, users: &Value, pc: &[String], server: &[String]) -> (Value, Vec<String>) {
    let mut lost: Vec<String> = vec![];
    let mut named = vec![];
    let mut volume = None;
    let voice_of = |id: &Value| {
        let a = aliases["aliases"].as_array().into_iter().flatten().find(|a| a["id"] == *id)?;
        let v = ours(a["voices"][0]["name"].as_str()?, pc, server);
        (!v.is_empty()).then_some((v, a["voices"][0]["volume"].as_f64()))
    };
    for a in aliases["aliases"].as_array().into_iter().flatten() {
        let Some(name) = a["name"].as_str() else { continue };
        match voice_of(&a["id"]) {
            Some((v, _)) => named.push(json!({ "name": name, "voice": v })),
            None => lost.push(a["voices"][0]["name"].as_str().unwrap_or(name).to_string()),
        }
    }
    let mut patch = json!({
        "chat": if settings["sayEverything"] == false { "command" } else { "all" },
        "names": if settings["sayUserName"] != true { "never" } else if settings["sayUsernameLastDifferent"] == true { "change" } else { "always" },
        "words": settings["maxWords"], "aliases": named, "compat": { "port": settings["websockets"]["port"] },
        "events": { "on": settings["events"]["speak"] != false }
    });
    if let Some((v, loud)) = voice_of(&settings["defaultVoice"]) {
        patch["voice"] = json!(v);
        volume = loud;
    }
    if let Some(v) = volume {
        patch["volume"] = json!((v * settings["volume"].as_f64().unwrap_or(1.0) * 100.0).round() as i64);
    }
    for (kind, theirs) in [("follow", "follows"), ("sub", "subscriptions"), ("resub", "subscriptions"), ("gift", "giftBomb"), ("raid", "raids"), ("cheer", "cheers"), ("tip", "donations")] {
        if let Some(on) = settings["events"][theirs].as_bool() {
            patch["events"][kind] = json!({ "on": on });
        }
    }
    let texts = |v: &Value| v.as_array().into_iter().flatten().filter_map(|i| i.as_str().or(i["word"].as_str()).or(i["text"].as_str()).map(String::from)).collect::<Vec<_>>();
    patch["skip"] = json!(texts(&settings["ignorePrefixes"]));
    patch["block"] = json!(texts(&settings["badWords"]));
    if let Some(c) = texts(&settings["speakingCommands"]).into_iter().find(|c| c.chars().any(char::is_alphanumeric)) {
        patch["command"] = json!(c);
    }
    let people = || users["users"].as_object().into_iter().flatten().map(|(_, u)| u);
    patch["mute"] = json!(people().filter(|u| u["ignored"] == true).filter_map(|u| u["name"].as_str()).collect::<Vec<_>>());
    patch["viewers"] = json!(people().filter_map(|u| Some(json!({ "name": u["name"].as_str()?, "voice": voice_of(&u["voice"])?.0 }))).collect::<Vec<_>>());
    lost.sort();
    lost.dedup();
    (patch, lost)
}

/// Copies what has a place here. Its files are only read.
pub async fn import(hub: &Hub, folder: Option<&Path>) -> Reply {
    let folder = folder.ok_or((404, "no_speakerbot"))?;
    let settings = read(folder, "settings.json");
    if !settings.is_object() {
        return Err((404, "no_speakerbot"));
    }
    let server = hub.speech_settings()["server"].as_str().unwrap_or("").to_string();
    let found = if server.is_empty() { vec![] } else { crate::voices::on_server(&server).await.unwrap_or_default() };
    let (patch, lost) = translate(&settings, &read(folder, "voicealiases.dat"), &read(folder, "users.dat"), &crate::voices::on_pc().await, &found);
    hub.patch(&json!({ "speech": patch }))?;
    Ok(json!({ "ok": true, "lost": lost }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brings_over_voices_rules_and_people() {
        let settings = json!({
            "sayEverything": true, "sayUserName": false, "maxWords": 80, "volume": 1.0, "defaultVoice": "b", "websockets": { "port": 7580 }, "speakingCommands": ["!\"", "!decir"], "ignorePrefixes": ["!"],
            "badWords": ["feo"], "events": { "speak": true, "follows": false, "raids": true }
        });
        let aliases = json!({ "aliases": [
            { "id": "a", "name": "jarvis", "voices": [{ "name": "VoiceLab Mora Suave", "volume": 0.85 }] }, { "id": "b", "name": "zira", "voices": [{ "name": "Microsoft Zira Desktop", "volume": 0.5 }] },
            { "id": "c", "name": "gone", "voices": [{ "name": "Microsoft Dalia" }] }] });
        let users = json!({ "users": { "twitch_1": { "name": "ana", "voice": "a", "ignored": false }, "twitch_2": { "name": "spam", "voice": null, "ignored": true } } });
        let (patch, lost) = translate(&settings, &aliases, &users, &["Microsoft Zira Desktop".into()], &["Suave".into(), "Mora Suave".into()]);
        let s = crate::store::clean(&json!({ "speech": patch }))["speech"].take();
        assert_eq!(s["aliases"], json!([{ "name": "jarvis", "voice": "server:Mora Suave" }, { "name": "zira", "voice": "pc:Microsoft Zira Desktop" }]));
        assert_eq!((&s["voice"], &s["volume"], &s["words"], &s["compat"]["port"], &s["command"]), (&json!("pc:Microsoft Zira Desktop"), &json!(50), &json!(80), &json!(7580), &json!("!decir")));
        assert_eq!((&s["events"]["follow"]["on"], &s["events"]["raid"]["on"], &s["mute"], &s["block"], &s["skip"]), (&json!(false), &json!(true), &json!(["spam"]), &json!(["feo"]), &json!(["!"])));
        assert_eq!(s["viewers"], json!([{ "name": "ana", "voice": "server:Mora Suave" }]));
        assert_eq!(lost, ["Microsoft Dalia"]);
    }
}
