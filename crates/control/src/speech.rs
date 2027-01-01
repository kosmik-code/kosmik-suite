//! Reads the chat and what happens on stream out loud. Which lines, in which words and with which voice is
//! decided here; the hub keeps the queue, and `run` speaks it one line at a time.

use crate::hub::Hub;
use crate::voices::{self, Clip, Order};
use kosmik_core::link::ObsLink;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

/// What can be announced, with its words in Spanish and in English. An empty phrase in the settings means these.
pub const EVENTS: [(&str, &str, &str); 8] = [
    ("follow", "{name} te empezó a seguir", "{name} just followed"),
    ("sub", "{name} se suscribió", "{name} just subscribed"),
    ("resub", "{name} renovó su suscripción. {text}", "{name} subscribed again. {text}"),
    ("gift", "{name} regaló suscripciones: {n}", "{name} gifted subs: {n}"),
    ("raid", "Raid de {name} con {n} personas", "Raid from {name} with {n} people"),
    ("cheer", "{name} mandó {n} {unit}. {text}", "{name} sent {n} {unit}. {text}"),
    ("tip", "{name} donó {amount}. {text}", "{name} tipped {amount}. {text}"),
    ("reward", "{name} canjeó {label}. {text}", "{name} redeemed {label}. {text}"),
];

fn list<'a>(v: &'a Value) -> impl Iterator<Item = &'a str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}
fn is_picture(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE00..=0xFE0F | 0x200D | 0x20E3 | 0xE0000..=0xE007F)
}
fn is_address(word: &str) -> bool {
    let w = word.to_lowercase();
    w.contains("://") || w.starts_with("www.") || w.split_once('/').map_or(w.as_str(), |p| p.0).rsplit_once('.').is_some_and(|(before, end)| {
        before.len() > 1 && before.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c)) && ["com", "net", "org", "tv", "gg", "io", "me", "be", "ar", "es", "ly", "xyz", "live", "app", "link"].contains(&end.trim_end_matches(['!', '?', ',', ')']))
    })
}
/// Letters and digits make a word. Everything else is between words.
fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}
/// "alan_92" is easier to hear as "alan 92".
fn spoken_name(name: &str) -> String {
    name.trim_start_matches('@').chars().map(|c| if c == '_' || is_picture(c) { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A message as it is said, or None when nothing is left of it or it has a word that is never read.
pub fn words(cfg: &Value, text: &str, emotes: &HashSet<String>) -> Option<String> {
    let mut text = text.to_string();
    // ":name:" and "[emote:1:name]" may be stuck to other words.
    if cfg["emotes"] != true {
        while let Some((from, to)) = text.find("[emote:").and_then(|a| Some((a, a + text[a..].find(']')? + 1))) {
            text.replace_range(from..to, " ");
        }
        for e in emotes.iter().filter(|e| e.len() > 2 && e.starts_with(':') && e.ends_with(':')) {
            text = text.replace(e.as_str(), " ");
        }
    }
    let blocked: Vec<String> = list(&cfg["block"]).map(str::to_lowercase).collect();
    let swaps: Vec<(String, &str)> = cfg["swap"].as_array().into_iter().flatten().filter_map(|s| Some((s["from"].as_str()?.to_lowercase(), s["to"].as_str()?))).collect();
    let mut out: Vec<String> = vec![];
    for word in text.split_whitespace() {
        let plain = bare(word);
        if blocked.iter().any(|b| *b == plain || *b == word.to_lowercase()) {
            return None;
        }
        if is_address(word) || cfg["emotes"] != true && emotes.contains(word) {
            continue;
        }
        if let Some((from, to)) = swaps.iter().find(|(from, _)| *from == plain || *from == word.to_lowercase()) {
            // Keeps the comma or question mark that was around it.
            let (a, b) = if *from == plain { edges(word) } else { ("", "") };
            out.push(format!("{a}{to}{b}"));
            continue;
        }
        let mut said = String::new();
        let (mut last, mut times) = (' ', 0);
        for c in word.chars().filter(|c| !c.is_control() && (cfg["emotes"] == true || !is_picture(*c))) {
            times = if c == last { times + 1 } else { 1 };
            last = c;
            // "holaaaaaaaa" is heard the same with three.
            if times <= 3 || c.is_ascii_digit() {
                said.push(c);
            }
        }
        // Nobody says a word this long; it is a way of blocking the queue.
        if !said.is_empty() {
            out.push(said.chars().take(40).collect());
        }
    }
    out.truncate(cfg["words"].as_u64().unwrap_or(100).max(1) as usize);
    let text: String = out.join(" ").chars().take(1000).collect();
    text.chars().any(char::is_alphanumeric).then_some(text)
}
fn edges(word: &str) -> (&str, &str) {
    let inside = word.trim_matches(|c: char| !c.is_alphanumeric());
    word.split_once(inside).unwrap_or(("", ""))
}

/// The kind of announcement an event is.
pub fn event_of(item: &Value) -> Option<&'static str> {
    Some(match item["type"].as_str()? {
        "follow" | "subscriber" => "follow",
        "sub" | "member" => "sub",
        "resub" | "milestone" => "resub",
        "gift" => "gift",
        "raid" => "raid",
        "cheer" | "kicks" => "cheer",
        "superchat" | "tip" => "tip",
        "reward" => "reward",
        _ => return None,
    })
}

/// What is said about an event, or None when it isn't announced.
pub fn announce(cfg: &Value, item: &Value, emotes: &HashSet<String>) -> Option<String> {
    let kind = event_of(item)?;
    let e = &cfg["events"];
    if e["on"] != true || e[kind]["on"] != true {
        return None;
    }
    let spanish = cfg["lang"] != "en";
    let usual = EVENTS.iter().find(|x| x.0 == kind).map(|x| if spanish { x.1 } else { x.2 })?;
    let phrase = e[kind]["text"].as_str().filter(|t| !t.trim().is_empty()).unwrap_or(usual);
    let who = if item["anonymous"] == true || item["author"] == "" { if spanish { "Alguien" } else { "Someone" }.to_string() } else { spoken_name(item["author"].as_str().unwrap_or("")) };
    // Somebody's message can have a word that is never read. The event itself is still announced.
    let text = words(cfg, item["text"].as_str().unwrap_or(""), emotes).unwrap_or_default();
    let n = item["count"].as_i64().unwrap_or(1).to_string();
    let plain = |k: &str| item[k].as_str().unwrap_or("").to_string();
    let unit = if item["type"] == "kicks" { "kicks" } else { "bits" };
    let mut said = String::new();
    let mut rest = phrase;
    // One pass: a name that looks like "{text}" stays a name.
    while let Some(a) = rest.find('{') {
        said.push_str(&rest[..a]);
        rest = &rest[a..];
        let known = [("{name}", &who), ("{n}", &n), ("{text}", &text), ("{amount}", &plain("amount")), ("{label}", &plain("label")), ("{unit}", &unit.to_string()), ("{platform}", &plain("source"))]
            .into_iter().find(|(k, _)| rest.starts_with(k)).map(|(k, v)| (k.len(), v.clone()));
        let (len, value) = known.unwrap_or((1, "{".into()));
        said.push_str(&value);
        rest = &rest[len..];
    }
    said.push_str(rest);
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    (!said.is_empty()).then_some(said)
}

/// What is said of a chat message, or None when it stays silent. `last` is who spoke before.
pub fn chat(cfg: &Value, item: &Value, emotes: &HashSet<String>, last: &str) -> Option<String> {
    let source = item["source"].as_str()?;
    if cfg["platforms"][source] != true || item["own"] == true && cfg["own"] != true {
        return None;
    }
    let is = |name: &str| ["author", "login"].iter().any(|k| item[*k].as_str().is_some_and(|n| n.trim_start_matches('@').eq_ignore_ascii_case(name)));
    if list(&cfg["mute"]).any(is) {
        return None;
    }
    let trusted = item["mod"] == true || item["own"] == true;
    match cfg["who"].as_str() {
        Some("mods") if !trusted => return None,
        Some("subs") if !trusted && item["sub"] != true => return None,
        _ => {}
    }
    let text = item["text"].as_str()?.trim();
    let command = cfg["command"].as_str().filter(|c| !c.is_empty()).unwrap_or("!say");
    let asked = text.split_once(char::is_whitespace).filter(|(c, _)| c.eq_ignore_ascii_case(command)).map(|(_, t)| t);
    let text = match (asked, cfg["chat"].as_str()) {
        (_, Some("off")) => return None,
        (Some(t), _) => t,
        (None, Some("command")) => return None,
        (None, _) if list(&cfg["skip"]).any(|p| !p.is_empty() && text.starts_with(p)) => return None,
        (None, _) => text,
    };
    let said = words(cfg, text, emotes)?;
    let author = item["author"].as_str().unwrap_or("");
    let name = match cfg["names"].as_str() {
        Some("always") => true,
        Some("change") => last != author,
        _ => false,
    };
    Some(if !name { said } else if cfg["lang"] == "en" { format!("{} says: {said}", spoken_name(author)) } else { format!("{} dice: {said}", spoken_name(author)) })
}

/// The voice for a line. `rolls`: how many times this viewer asked for another one.
pub fn voice(cfg: &Value, item: &Value, rolls: i64) -> String {
    let usual = cfg["voice"].as_str().filter(|v| !v.is_empty()).unwrap_or("pc:").to_string();
    if item["kind"] != "chat" {
        return cfg["events"]["voice"].as_str().filter(|v| !v.is_empty()).map_or(usual, String::from);
    }
    let fixed = cfg["viewers"].as_array().into_iter().flatten().find(|v| {
        ["author", "login"].iter().any(|k| item[*k].as_str().zip(v["name"].as_str()).is_some_and(|(a, b)| a.trim_start_matches('@').eq_ignore_ascii_case(b)))
    }).and_then(|v| v["voice"].as_str()).filter(|v| !v.is_empty());
    if let Some(v) = fixed {
        return v.into();
    }
    let pool: Vec<&str> = list(&cfg["pool"]).collect();
    if cfg["each"] != true || pool.is_empty() {
        return usual;
    }
    // The same person always gets the same one, without keeping a list of everybody.
    let who = format!("{}/{}", item["source"].as_str().unwrap_or(""), [&item["userId"], &item["author"]].into_iter().find_map(|v| v.as_str().filter(|s| !s.is_empty())).unwrap_or(""));
    let sum = who.bytes().fold(5381u64, |h, b| h.wrapping_mul(33) ^ b as u64);
    pool[((sum % pool.len() as u64) + rolls as u64) as usize % pool.len()].into()
}

// ---------- speaking ----------

/// Air between two lines.
const GAP: Duration = Duration::from_millis(250);
/// How long the source in OBS has to say that it started.
const OBS_STARTS: Duration = Duration::from_millis(1500);

struct Job {
    line: Value,
    clip: Arc<Clip>,
}

fn start(hub: &Hub, line: Value) -> Job {
    let cfg = hub.speech_settings();
    let clip = voices::make(Order {
        voice: line["voice"].as_str().unwrap_or("").into(), text: line["say"].as_str().unwrap_or("").into(),
        speed: cfg["speed"].as_i64().unwrap_or(100), server: cfg["server"].as_str().unwrap_or("").into(),
    });
    hub.speech_making(&line, &clip);
    Job { line, clip }
}

/// Speaks for as long as the program runs. The next line is made while one is heard, so a slow voice waits less.
pub async fn run(hub: Arc<Hub>, obs: Arc<ObsLink>, port: u16) {
    let mut next: Option<Job> = None;
    loop {
        let job = match next.take() {
            Some(j) => j,
            None => match hub.speech_next() {
                Some(line) => start(&hub, line),
                None => {
                    hub.speech_wait().await;
                    continue;
                }
            },
        };
        job.clip.until(|c| c.ready().then_some(())).await;
        let Some(job) = usable(&hub, job).await else { continue };
        // Paused while it was being made: it waits with the rest.
        while hub.speech_paused() && !job.clip.cancelled() {
            tokio::select! { _ = hub.speech_wait() => {}, _ = job.clip.until(|c| c.cancelled().then_some(())) => {} }
        }
        if job.clip.cancelled() {
            hub.speech_over(&job.line, None);
            continue;
        }
        let heard = hear(&hub, &obs, port, &job);
        tokio::pin!(heard);
        loop {
            tokio::select! {
                result = &mut heard => { hub.speech_over(&job.line, result.err()); break }
                _ = tokio::time::sleep(Duration::from_millis(100)), if next.is_none() => {
                    if let Some(line) = hub.speech_next() { next = Some(start(&hub, line)) }
                }
            }
        }
        tokio::time::sleep(GAP).await;
    }
}

/// The line as it was made, or made again with the other voice when that failed.
async fn usable(hub: &Arc<Hub>, job: Job) -> Option<Job> {
    let Some(why) = job.clip.failed().filter(|_| !job.clip.cancelled()) else { return Some(job) };
    let voice = job.line["voice"].as_str().unwrap_or("").to_string();
    crate::log::line(format!("[speech] {voice}: {why}"));
    let backup = hub.speech_settings()["backup"].as_str().unwrap_or("").to_string();
    if backup.is_empty() || backup == voice {
        hub.speech_over(&job.line, Some(why));
        return None;
    }
    let mut line = job.line;
    line["voice"] = json!(backup);
    let job = start(hub, line);
    job.clip.until(|c| c.ready().then_some(())).await;
    if let Some(again) = job.clip.failed().filter(|_| !job.clip.cancelled()) {
        crate::log::line(format!("[speech] {backup}: {again}"));
        hub.speech_over(&job.line, Some(why));
        return None;
    }
    hub.speech_trouble(Some(why));
    Some(job)
}

async fn hear(hub: &Arc<Hub>, obs: &Arc<ObsLink>, port: u16, job: &Job) -> Result<(), String> {
    let cfg = hub.speech_settings();
    let clip = &job.clip;
    let in_obs = cfg["place"] == "obs" && hub.speech_pages() && crate::obs::heard(obs, port).await;
    hub.speech_now(&job.line, in_obs);
    if in_obs {
        let _ = tokio::time::timeout(OBS_STARTS, clip.until(|c| (c.taken() || c.cancelled()).then_some(()))).await;
        // Whoever takes it first plays it, so it is never heard twice.
        if !clip.take() {
            let finished = async {
                loop {
                    let limit = clip.length().map_or(Duration::from_secs(300), |l| l + Duration::from_secs(5));
                    let known = clip.length().is_some();
                    let over = clip.until(|c| (c.over() || !known && c.length().is_some()).then(|| c.over()));
                    if tokio::time::timeout(limit, over).await.unwrap_or(true) { break }
                }
            };
            finished.await;
            return Ok(());
        }
        hub.speech_now(&job.line, false);
    }
    clip.take();
    let (c, device, volume) = (clip.clone(), cfg["device"].as_str().unwrap_or("").to_string(), cfg["volume"].as_i64().unwrap_or(85));
    tokio::task::spawn_blocking(move || voices::play(&c, &device, volume)).await.unwrap_or_else(|e| Err(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(patch: Value) -> Value {
        let mut c = crate::store::clean(&json!({ "speech": patch }))["speech"].take();
        c["on"] = json!(true);
        c
    }
    fn set(names: &[&str]) -> HashSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }
    fn msg(author: &str, text: &str) -> Value {
        json!({ "kind": "chat", "source": "Twitch", "author": author, "login": author.to_lowercase(), "userId": author, "text": text })
    }

    #[test]
    fn a_message_is_said_without_what_cannot_be_said() {
        let c = cfg(json!({ "block": ["feo"], "swap": [{ "from": "xq", "to": "porque" }, { "from": "<3", "to": "corazón" }], "words": 6 }));
        let say = |t: &str| words(&c, t, &set(&["Kappa", ":_kosmikHi:"]));
        assert_eq!(say("hola Kappa https://x.com/a 🎮 chau").as_deref(), Some("hola chau"));
        assert_eq!(say("mirá:_kosmikHi:esto [emote:12:hey]").as_deref(), Some("mirá esto"));
        assert_eq!(say("holaaaaaaaaa 100000").as_deref(), Some("holaaa 100000"));
        assert_eq!(say("¿xq? <3").as_deref(), Some("¿porque? corazón"));
        assert_eq!(say("uno dos tres cuatro cinco seis siete").as_deref(), Some("uno dos tres cuatro cinco seis"));
        assert_eq!(say("qué FEO!"), None);
        assert_eq!([say("Kappa 🎮"), say("twitch.tv/alguien"), say("???")], [None, None, None]);
        assert_eq!(say("bueno...chau y.todo").as_deref(), Some("bueno...chau y.todo"), "not every dot is an address");
        assert_eq!(say(&"a".repeat(500)).map(|s| s.len()), Some(3));
        let all = cfg(json!({ "emotes": true }));
        assert_eq!(words(&all, "hola Kappa", &set(&["Kappa"])).as_deref(), Some("hola Kappa"));
    }

    #[test]
    fn who_is_read_follows_the_settings() {
        let none = set(&[]);
        let say = |patch: Value, m: &Value, last: &str| chat(&cfg(patch), m, &none, last);
        let m = msg("alan_92", "buenas");
        assert_eq!(say(json!({}), &m, "").as_deref(), Some("buenas"));
        assert_eq!(say(json!({}), &msg("a", "!dado"), ""), None);
        assert_eq!(say(json!({}), &msg("a", "!say hola"), "").as_deref(), Some("hola"));
        assert_eq!(say(json!({ "chat": "command" }), &m, ""), None);
        assert_eq!(say(json!({ "chat": "command", "command": "!Decir" }), &msg("a", "!decir hola"), "").as_deref(), Some("hola"));
        assert_eq!(say(json!({ "chat": "off" }), &msg("a", "!say hola"), ""), None);
        assert_eq!(say(json!({ "mute": ["@Alan_92"] }), &m, ""), None);
        assert_eq!(say(json!({ "platforms": { "Twitch": false } }), &m, ""), None);
        assert_eq!(say(json!({ "names": "always" }), &m, "").as_deref(), Some("alan 92 dice: buenas"));
        assert_eq!(say(json!({ "names": "change", "lang": "en" }), &m, "x").as_deref(), Some("alan 92 says: buenas"));
        assert_eq!(say(json!({ "names": "change" }), &m, "alan_92").as_deref(), Some("buenas"));
        let mut own = m.clone();
        own["own"] = json!(true);
        assert!(say(json!({ "who": "mods" }), &own, "").is_some() && say(json!({ "own": false }), &own, "").is_none());
        let mut sub = m.clone();
        sub["sub"] = json!(true);
        assert!(say(json!({ "who": "subs" }), &sub, "").is_some() && say(json!({ "who": "subs" }), &m, "").is_none() && say(json!({ "who": "mods" }), &sub, "").is_none());
    }

    #[test]
    fn events_are_announced_in_the_chosen_words() {
        let none = set(&[]);
        let raid = json!({ "kind": "event", "type": "raid", "source": "Twitch", "author": "ana_b", "count": 12, "text": "" });
        assert_eq!(announce(&cfg(json!({})), &raid, &none).as_deref(), Some("Raid de ana b con 12 personas"));
        assert_eq!(announce(&cfg(json!({ "lang": "en" })), &raid, &none).as_deref(), Some("Raid from ana b with 12 people"));
        assert_eq!(announce(&cfg(json!({ "events": { "raid": { "text": "¡{n} de {name}! {otro}" } } })), &raid, &none).as_deref(), Some("¡12 de ana b! {otro}"));
        assert_eq!(announce(&cfg(json!({ "events": { "raid": { "on": false } } })), &raid, &none), None);
        assert_eq!(announce(&cfg(json!({ "events": { "on": false } })), &raid, &none), None);
        let tip = json!({ "kind": "event", "type": "superchat", "source": "YouTube", "author": "{text}", "amount": "$5", "text": "feo" });
        assert_eq!(announce(&cfg(json!({ "block": ["feo"] })), &tip, &none).as_deref(), Some("{text} donó $5."));
        let reward = json!({ "kind": "event", "type": "reward", "author": "x", "label": "Agua" });
        assert_eq!(announce(&cfg(json!({})), &reward, &none), None, "off until asked for");
    }

    #[test]
    fn everybody_keeps_their_voice_until_they_ask_for_another() {
        let c = cfg(json!({ "voice": "pc:A", "each": true, "pool": ["pc:1", "pc:2", "pc:3"], "viewers": [{ "name": "Ana", "voice": "pc:X" }], "events": { "voice": "pc:E" } }));
        let m = msg("beto", "x");
        assert_eq!(voice(&c, &m, 0), voice(&c, &m, 0));
        assert_eq!((0..3).map(|n| voice(&c, &m, n)).collect::<HashSet<_>>().len(), 3);
        assert_eq!(voice(&c, &msg("ana", "x"), 1), "pc:X");
        assert_eq!(voice(&c, &json!({ "kind": "event" }), 0), "pc:E");
        assert_eq!(voice(&cfg(json!({})), &m, 0), "pc:");
    }
}
