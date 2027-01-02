//! control.json: presets, overlay settings and saved moments. Every write goes through `clean`, so a
//! page can only store known fields of a sane size.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub const PLATFORMS: [&str; 3] = ["Twitch", "Kick", "YouTube"];
pub const SCREENS: [&str; 3] = ["starting", "brb", "ending"];
pub const OVERLAYS: [&str; 20] = [
    "chat", "featured", "poll", "song", "topic", "timer", "title", "uptime", "counter", "screen", "credits",
    "alert", "goal", "latest", "viewers", "links", "camera", "emotes", "clock", "speech",
];
/// What a copy of an overlay has for itself. The rest (your topic, counters, goal numbers) is one for all.
const OWN: [(&str, &[&str]); 19] = [
    ("chat", &["platform", "style", "size", "limit", "fade", "delay", "commands", "events", "ignore", "pictures"]),
    ("featured", &["layout"]), ("poll", &["layout"]), ("counter", &["layout"]), ("screen", &["layout"]), ("credits", &["layout"]),
    ("song", &["layout", "progress", "tint", "paused", "seconds", "scroll"]), ("timer", &["es", "en"]), ("title", &["seconds"]), ("uptime", &["label"]),
    ("clock", &["layout", "hours", "seconds", "date", "label", "every"]), ("goal", &["follow", "sub", "custom"]),
    ("alert", &["text", "follow", "sub", "support", "raid", "reward", "sound", "volume"]),
    ("latest", &["layout", "follow", "sub", "support", "raid"]), ("viewers", &["each"]),
    ("links", &["layout", "seconds", "rest", "list"]), ("camera", &["shape", "name", "line"]), ("emotes", &["when", "size", "limit"]), ("speech", &["layout", "text"]),
];
/// The pieces overlays are made of. Each one can have its own letters and colour.
const PARTS: [&str; 12] = ["name", "body", "label", "title", "number", "second", "event", "icon", "badge", "art", "photo", "bar"];
pub const GOALS: [&str; 3] = ["follow", "sub", "custom"];
pub const LATEST: [&str; 4] = ["follow", "sub", "support", "raid"];
const LINKS: [&str; 10] = ["Twitch", "Kick", "YouTube", "Discord", "Instagram", "TikTok", "X", "Bluesky", "Web", "Text"];

pub struct Store {
    file: PathBuf,
    pub data: Value,
}

fn text(v: &Value, max: usize, fallback: &str) -> Value {
    json!(v.as_str().unwrap_or(fallback).chars().filter(|c| !c.is_control()).take(max).collect::<String>())
}
fn number(v: &Value, min: i64, max: i64, fallback: i64) -> Value {
    json!(v.as_i64().or_else(|| v.as_f64().map(|n| n as i64)).unwrap_or(fallback).clamp(min, max))
}
fn choice(v: &Value, options: &[&str]) -> Value {
    json!(v.as_str().filter(|s| options.contains(s)).unwrap_or(options[0]))
}
fn flag(v: &Value, fallback: bool) -> Value {
    json!(v.as_bool().unwrap_or(fallback))
}

/// Names of people, with or without the @ in front.
fn people(v: &Value) -> Value {
    json!(v.as_array().into_iter().flatten().take(200).filter_map(Value::as_str)
        .map(|s| text(&json!(s.trim().trim_start_matches('@')), 60, "")).filter(|s| s != "").collect::<Vec<_>>())
}

fn preset(p: &Value) -> Value {
    let mut out = json!({
        "name": text(&p["name"], 80, ""), "game": text(&p["game"], 140, ""), "title": text(&p["title"], 300, "")
    });
    for name in PLATFORMS {
        out[name] = json!({
            "override": text(&p[name]["override"], 300, ""),
            "category": text(&p[name]["category"], 140, ""),
            "off": flag(&p[name]["off"], false)
        });
    }
    out
}

fn color(v: &Value) -> Value {
    let s = v.as_str().unwrap_or("");
    json!(if s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) { s } else { "" })
}
/// Which overlay an id is for: "chat", or "chat-k3x9" for a copy of it.
pub fn kind_of(id: &str) -> Option<&'static str> {
    let (kind, copy) = id.split_once('-').map_or((id, None), |(k, c)| (k, Some(c)));
    let fine = copy.is_none_or(|c| (3..=12).contains(&c.len()) && c.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
    OVERLAYS.iter().copied().find(|k| *k == kind && fine)
}
/// Any font by its name, with nothing that could end the CSS text it goes into.
fn font(v: &Value) -> Value {
    // Up to 0.2.5 there were seven, by a short name.
    let old = [("segoe", "Segoe UI"), ("bahnschrift", "Bahnschrift"), ("consolas", "Consolas"), ("georgia", "Georgia"), ("trebuchet", "Trebuchet MS"), ("cambria", "Cambria"), ("impact", "Impact")];
    let name = v.as_str().unwrap_or("");
    let name = old.iter().find(|o| o.0 == name).map_or(name, |o| o.1);
    json!(name.chars().filter(|c| !c.is_control() && !"\"'\\;{}<>".contains(*c)).take(80).collect::<String>().trim())
}
fn maybe(v: &Value, min: i64, max: i64) -> Value {
    if v.is_number() { number(v, min, max, min) } else { Value::Null }
}
/// How one overlay looks. Null or an empty text means "as its look has it".
fn design(v: &Value) -> Value {
    let mut parts = Map::new();
    for id in PARTS {
        let p = &v["parts"][id];
        let part = json!({
            "size": maybe(&p["size"], 30, 300), "color": color(&p["color"]), "font": font(&p["font"]), "weight": maybe(&p["weight"], 100, 900),
            "space": maybe(&p["space"], -3, 20), "caps": choice(&p["caps"], &["", "upper", "normal"]), "italic": choice(&p["italic"], &["", "yes", "no"]),
            "hide": flag(&p["hide"], false)
        });
        if part.as_object().into_iter().flatten().any(|(_, v)| !(v.is_null() || v == "" || v == false)) {
            parts.insert(id.into(), part);
        }
    }
    let css: String = v["css"].as_str().unwrap_or("").chars().filter(|c| !c.is_control() || "\n\t".contains(*c)).take(12_000).collect();
    json!({
        "look": choice(&v["look"], &LOOKS),
        "accent": color(&v["accent"]), "panel": color(&v["panel"]), "panel2": color(&v["panel2"]), "angle": maybe(&v["angle"], 0, 360),
        "text": color(&v["text"]), "opacity": maybe(&v["opacity"], 0, 100), "radius": maybe(&v["radius"], 0, 100), "font": font(&v["font"]),
        "frame": choice(&v["frame"], &["", "none", "outline", "shadow", "hard"]),
        "border": maybe(&v["border"], 0, 12), "borderColor": color(&v["borderColor"]), "shadow": maybe(&v["shadow"], 0, 48),
        "outline": maybe(&v["outline"], 0, 6), "outlineColor": color(&v["outlineColor"]), "pad": maybe(&v["pad"], 0, 80),
        "motion": choice(&v["motion"], &["", "off", "fade", "slide", "down", "left", "right", "pop", "flip"]),
        "speed": maybe(&v["speed"], 0, 1500), "idle": choice(&v["idle"], &["", "float", "sway", "pulse"]), "tilt": maybe(&v["tilt"], -10, 10),
        "parts": parts, "css": css
    })
}

const LOOKS: [&str; 9] = ["studio", "daylight", "pixel", "print", "trackside", "bubble", "blueprint", "marquee", "ticket"];

/// The options each kind of overlay has besides its design.
fn content(o: &Value) -> Value {
    let mut goals = Map::new();
    for (id, target) in GOALS.into_iter().zip([100, 10, 10]) {
        let g = &o["goal"][id];
        goals.insert(id.into(), json!({
            "show": flag(&g["show"], id == "follow"), "name": text(&g["name"], 60, ""),
            "value": number(&g["value"], 0, 9_999_999, 0), "target": number(&g["target"], 1, 9_999_999, target)
        }));
    }
    goals.insert("fresh".into(), flag(&o["goal"]["fresh"], false));
    let links: Vec<Value> = o["links"]["list"].as_array().into_iter().flatten().take(8)
        .map(|l| json!({ "kind": choice(&l["kind"], &LINKS), "text": text(&l["text"], 80, "") })).collect();
    json!({
        "featured": {
            "seconds": number(&o["featured"]["seconds"], 0, 120, 12), "layout": choice(&o["featured"]["layout"], &["card", "bar"])
        },
        "poll": { "layout": choice(&o["poll"]["layout"], &["card", "wide"]) },
        "counter": { "layout": choice(&o["counter"]["layout"], &["row", "column", "versus"]) },
        "screen": { "layout": choice(&o["screen"]["layout"], &["card", "split"]) },
        "credits": { "layout": choice(&o["credits"]["layout"], &["roll", "pages"]) },
        "song": {
            "layout": choice(&o["song"]["layout"], &["card", "compact", "cover"]),
            "progress": flag(&o["song"]["progress"], true), "tint": flag(&o["song"]["tint"], false),
            "paused": choice(&o["song"]["paused"], &["hide", "keep"]),
            "seconds": number(&o["song"]["seconds"], 0, 120, 0), "scroll": number(&o["song"]["scroll"], 0, 60, 6), "any": flag(&o["song"]["any"], false)
        },
        "topic": { "text": text(&o["topic"]["text"], 160, ""), "show": flag(&o["topic"]["show"], false) },
        "timer": { "es": text(&o["timer"]["es"], 60, ""), "en": text(&o["timer"]["en"], 60, "") },
        "title": { "seconds": number(&o["title"]["seconds"], 0, 120, 12) },
        "uptime": { "label": flag(&o["uptime"]["label"], true) },
        "clock": {
            "layout": choice(&o["clock"]["layout"], &["alone", "beside", "turns"]), "hours": choice(&o["clock"]["hours"], &["24", "12"]),
            "seconds": flag(&o["clock"]["seconds"], false), "date": flag(&o["clock"]["date"], false),
            "label": text(&o["clock"]["label"], 40, ""), "every": number(&o["clock"]["every"], 3, 600, 20)
        },
        "goal": goals,
        "alert": {
            "seconds": number(&o["alert"]["seconds"], 3, 30, 7), "text": flag(&o["alert"]["text"], true),
            "follow": flag(&o["alert"]["follow"], true), "sub": flag(&o["alert"]["sub"], true), "raid": flag(&o["alert"]["raid"], true),
            "support": flag(&o["alert"]["support"], true), "reward": flag(&o["alert"]["reward"], false),
            "sound": choice(&o["alert"]["sound"], &["none", "chime", "pop", "arcade"]), "volume": number(&o["alert"]["volume"], 0, 100, 40)
        },
        "latest": {
            "layout": choice(&o["latest"]["layout"], &["list", "turns"]),
            "follow": flag(&o["latest"]["follow"], true), "sub": flag(&o["latest"]["sub"], true),
            "support": flag(&o["latest"]["support"], true), "raid": flag(&o["latest"]["raid"], false)
        },
        "viewers": { "each": flag(&o["viewers"]["each"], true) },
        "links": { "layout": choice(&o["links"]["layout"], &["turns", "list"]), "seconds": number(&o["links"]["seconds"], 3, 120, 10), "rest": number(&o["links"]["rest"], 0, 900, 0), "list": links },
        "camera": {
            "shape": choice(&o["camera"]["shape"], &["wide", "classic", "square", "tall", "round"]),
            "name": text(&o["camera"]["name"], 40, ""), "line": text(&o["camera"]["line"], 60, "")
        },
        "emotes": { "when": choice(&o["emotes"]["when"], &["all", "combo"]), "size": number(&o["emotes"]["size"], 32, 200, 80), "limit": number(&o["emotes"]["limit"], 3, 60, 24) },
        "speech": { "layout": choice(&o["speech"]["layout"], &["card", "bar", "hidden"]), "text": flag(&o["speech"]["text"], true) },
        "chat": {
            "platform": choice(&o["chat"]["platform"], &["", "Twitch", "Kick", "YouTube"]),
            "style": choice(&o["chat"]["style"], &["cards", "plain", "rows"]),
            "size": number(&o["chat"]["size"], 12, 64, 28), "limit": number(&o["chat"]["limit"], 1, 50, 8),
            "fade": number(&o["chat"]["fade"], 0, 300, 30), "delay": number(&o["chat"]["delay"], 0, 10, 0),
            "commands": flag(&o["chat"]["commands"], false), "events": flag(&o["chat"]["events"], false),
            "ignore": people(&o["chat"]["ignore"]), "pictures": choice(&o["chat"]["pictures"], &["", "round", "soft", "square"])
        }
    })
}

/// A copy starts as the overlay it was made from and goes its own way.
fn copy(id: &str, c: &Value, base: &Value) -> Option<Value> {
    let kind = kind_of(id).filter(|k| *k != id)?;
    let mut mine = base[kind].clone();
    merge(&mut mine, &c["set"]);
    let mine = content(&json!({ kind: mine }))[kind].take();
    let mut set = Map::new();
    for k in OWN.iter().find(|o| o.0 == kind).map_or(&[][..], |o| o.1) {
        // Of a goal, only whether it shows: the numbers are the same everywhere.
        set.insert((*k).into(), if kind == "goal" { json!({ "show": mine[k]["show"] }) } else { mine[k].clone() });
    }
    Some(json!({ "name": text(&c["name"], 40, kind), "set": set }))
}

/// A list of short texts without empty ones.
fn texts(v: &Value, most: usize, max: usize) -> Value {
    json!(v.as_array().into_iter().flatten().filter_map(Value::as_str).map(|s| text(&json!(s.trim()), max, "")).filter(|s| s != "").take(most).collect::<Vec<_>>())
}
/// "server:Name" or "pc:Name". Anything else is nobody's voice.
fn voice(v: &Value) -> Value {
    let known = v.as_str().is_some_and(|s| ["server:", "pc:"].iter().any(|k| s.starts_with(k)));
    if known { text(v, 120, "") } else { json!("") }
}
/// Reading aloud: what is read, how, and with which voices.
fn speech(v: &Value) -> Value {
    let pairs = |list: &Value, a: &str, b: &str, second: &dyn Fn(&Value) -> Value| -> Vec<Value> {
        list.as_array().into_iter().flatten().take(200).filter_map(|i| {
            let first = text(&json!(i[a].as_str()?.trim().trim_start_matches('@')), 60, "");
            (first != "").then(|| json!({ a: first, b: second(&i[b]) }))
        }).collect()
    };
    let server = v["server"].as_str().unwrap_or("").trim().trim_end_matches('/');
    let server = server.strip_suffix("/v1").unwrap_or(server);
    let mut events = json!({ "on": flag(&v["events"]["on"], true), "voice": voice(&v["events"]["voice"]) });
    for (kind, _, _) in crate::speech::EVENTS {
        let e = &v["events"][kind];
        events[kind] = json!({ "on": flag(&e["on"], kind != "reward"), "text": text(&e["text"], 200, "") });
    }
    let platforms: Map<String, Value> = PLATFORMS.iter().map(|p| (p.to_string(), flag(&v["platforms"][p], true))).collect();
    let rolls: Map<String, Value> = v["rolls"].as_object().into_iter().flatten().filter(|(k, n)| k.len() <= 120 && n.is_u64()).take(1000).map(|(k, n)| (k.clone(), n.clone())).collect();
    json!({
        "on": flag(&v["on"], false), "when": choice(&v["when"], &["obs", "live", "always"]), "lang": choice(&v["lang"], &["", "es", "en"]),
        "platforms": platforms, "chat": choice(&v["chat"], &["all", "command", "off"]), "command": text(&json!(v["command"].as_str().unwrap_or("!say").split_whitespace().next().unwrap_or("!say")), 30, "!say"),
        "who": choice(&v["who"], &["all", "subs", "mods"]), "own": flag(&v["own"], true), "names": choice(&v["names"], &["never", "change", "always"]),
        "words": number(&v["words"], 1, 300, 100), "emotes": flag(&v["emotes"], false),
        "skip": if v["skip"].is_array() { texts(&v["skip"], 20, 10) } else { json!(["!"]) },
        "mute": people(&v["mute"]), "block": texts(&v["block"], 500, 60), "swap": pairs(&v["swap"], "from", "to", &|t| text(t, 120, "")),
        "voice": voice(&v["voice"]), "backup": voice(&v["backup"]), "rush": number(&v["rush"], 0, 20, 4), "limit": number(&v["limit"], 1, 60, 15), "old": number(&v["old"], 10, 900, 120),
        "volume": number(&v["volume"], 0, 100, 85), "speed": number(&v["speed"], 50, 200, 100),
        "place": choice(&v["place"], &["obs", "pc"]), "device": text(&v["device"], 200, ""),
        "server": if server.starts_with("http://") || server.starts_with("https://") { text(&json!(server), 200, "") } else { json!("") },
        "each": flag(&v["each"], false), "pool": v["pool"].as_array().into_iter().flatten().take(60).map(voice).filter(|p| p != "").collect::<Vec<_>>(),
        "reroll": text(&v["reroll"], 80, ""), "viewers": pairs(&v["viewers"], "name", "voice", &voice), "rolls": rolls,
        "events": events, "aliases": pairs(&v["aliases"], "name", "voice", &voice),
        "compat": { "on": flag(&v["compat"]["on"], true), "port": number(&v["compat"]["port"], 1024, 65535, 7680) }
    })
}

/// The Discord announcement. Its webhook isn't here: whoever has that address can write in the channel.
fn announce(v: &Value) -> Value {
    let each = |k: &str, f: &dyn Fn(&Value) -> Value| -> Value { PLATFORMS.iter().map(|p| (p.to_string(), f(&v[k][p]))).collect::<Map<_, _>>().into() };
    json!({
        "on": flag(&v["on"], false), "delay": number(&v["delay"], 0, 30, 1), "lang": choice(&v["lang"], &["", "es", "en"]),
        "text": text(&v["text"], 300, ""), "line": text(&v["line"], 300, ""),
        "mention": choice(&v["mention"], &["none", "here", "everyone", "role"]),
        "role": v["role"].as_str().unwrap_or("").chars().filter(char::is_ascii_digit).take(25).collect::<String>(),
        "every": number(&v["every"], 1, 60, 5), "picture": flag(&v["picture"], true), "viewers": flag(&v["viewers"], true),
        "end": choice(&v["end"], &["edit", "delete"]), "clip": flag(&v["clip"], true), "color": color(&v["color"]),
        "emoji": each("emoji", &|e| text(e, 80, "")), "platforms": each("platforms", &|p| flag(p, true))
    })
}
/// The last announcement: what is needed to go on with it, or to close it, after the program was restarted.
fn announced(v: &Value) -> Value {
    let links: Vec<Value> = v["platforms"].as_array().into_iter().flatten().filter(|p| p["name"].as_str().is_some_and(|n| PLATFORMS.contains(&n))).take(3)
        .map(|p| json!({ "name": p["name"], "url": text(&p["url"], 300, "") })).collect();
    json!({
        "id": v["id"].as_str().unwrap_or("").chars().filter(char::is_ascii_digit).take(25).collect::<String>(),
        "start": number(&v["start"], 0, i64::MAX, 0), "seen": number(&v["seen"], 0, i64::MAX, 0), "peak": number(&v["peak"], 0, 99_999_999, 0), "over": flag(&v["over"], true),
        "name": text(&v["name"], 80, ""), "title": text(&v["title"], 300, ""), "category": text(&v["category"], 140, ""),
        "picture": text(&v["picture"], 500, ""), "art": text(&v["art"], 300, ""), "platforms": links
    })
}

pub fn clean(v: &Value) -> Value {
    let mut presets = Map::new();
    for (id, p) in v["presets"].as_object().into_iter().flatten().take(300) {
        if p.is_object() && !id.is_empty() && id.len() <= 80 {
            presets.insert(id.clone(), preset(p));
        }
    }
    let o = &v["overlays"];
    let defaults = [
        ("starting", "Arrancamos en un toque", "Starting soon"),
        ("brb", "Ya vuelvo", "Be right back"),
        ("ending", "¡Gracias por pasar!", "Thanks for watching!"),
    ];
    let mut screens = Map::new();
    for (id, es, en) in defaults {
        let s = &o["screens"][id];
        screens.insert(id.into(), json!({
            "es": text(&s["es"], 80, es), "en": text(&s["en"], 80, en), "line": text(&s["line"], 140, ""),
            "info": flag(&s["info"], id != "ending")
        }));
    }
    let mut overlays = content(o);
    let copies: Map<String, Value> = o["copies"].as_object().into_iter().flatten()
        .filter_map(|(id, c)| Some((id.clone(), copy(id, c, &overlays)?))).take(40).collect();
    let mut own = Map::new();
    for id in OVERLAYS.into_iter().chain(copies.keys().map(String::as_str)) {
        let kind = kind_of(id).unwrap_or(id);
        let mut mine = o["own"][id].clone();
        // Up to 0.2.5 a general style was under the ones that had nothing chosen, up to 0.2.2 one look was for all of them.
        for (k, general) in o["style"].as_object().into_iter().flatten().filter(|_| kind == id) {
            if mine[k].is_null() || mine[k] == "" {
                mine[k] = general.clone();
            }
        }
        if mine["look"].is_null() {
            mine["look"] = o["look"].clone();
        }
        let mut s = design(&mine);
        // 0.2.0 kept this one elsewhere.
        let align = if id == "featured" && mine["align"].is_null() { &o["featured"]["align"] } else { &mine["align"] };
        let sides: &[&str] = if ["screen", "credits"].contains(&kind) { &["center", "left", "right"] } else { &["left", "center", "right"] };
        s["align"] = choice(align, sides);
        s["scale"] = number(&mine["scale"], 50, 200, 100);
        // The size of its source, when the usual one isn't enough.
        s["width"] = maybe(&mine["width"], 64, 4096);
        s["height"] = maybe(&mine["height"], 32, 4096);
        // Up to 0.2.0 one language was for all of them.
        let lang = if mine["lang"].is_null() { &o["lang"] } else { &mine["lang"] };
        s["lang"] = choice(lang, &["both", "es", "en"]);
        own.insert(id.into(), s);
    }
    let themes: Map<String, Value> = o["themes"].as_object().into_iter().flatten().filter(|(id, t)| t.is_object() && !id.is_empty() && id.len() <= 40).take(60)
        .map(|(id, t)| (id.clone(), json!({ "name": text(&t["name"], 40, ""), "design": design(&t["design"]) }))).collect();
    let counters: Vec<Value> = o["counters"].as_array().into_iter().flatten().filter(|c| c["id"].as_str().is_some_and(|i| !i.is_empty() && i.len() <= 80)).take(6)
        .map(|c| json!({ "id": c["id"], "name": text(&c["name"], 40, ""), "value": number(&c["value"], 0, 99_999, 0), "show": flag(&c["show"], true) })).collect();
    let moments: Vec<Value> = v["moments"].as_array().into_iter().flatten().filter(|m| m["at"].is_i64()).map(|m| json!({
        "at": m["at"], "offset": m["offset"].as_i64(), "note": text(&m["note"], 140, ""), "game": text(&m["game"], 140, ""),
        "marker": flag(&m["marker"], false), "clip": text(&m["clip"], 300, ""), "replay": text(&m["replay"], 400, "")
    })).collect();
    let skip = moments.len().saturating_sub(200);
    // Who came last, kept between streams.
    let mut latest = Map::new();
    for id in LATEST {
        let l = &v["latest"][id];
        latest.insert(id.into(), if l["author"].as_str().is_some_and(|a| !a.is_empty()) {
            json!({ "author": text(&l["author"], 80, ""), "source": text(&l["source"], 40, ""), "type": text(&l["type"], 20, ""),
                "count": l["count"].as_i64(), "amount": text(&l["amount"], 40, ""), "userId": text(&l["userId"], 80, ""), "login": text(&l["login"], 80, "") })
        } else { Value::Null });
    }
    for (k, v) in [("own", json!(own)), ("copies", json!(copies)), ("themes", json!(themes)), ("counters", json!(counters)), ("screens", json!(screens))] {
        overlays[k] = v;
    }
    json!({
        "version": 1,
        "bot": { "host": text(&v["bot"]["host"], 120, "127.0.0.1"), "port": number(&v["bot"]["port"], 1, 65535, 8081) },
        "preset": text(&v["preset"], 80, "manual"),
        "presets": presets,
        "chat": {
            "ignore": people(&v["chat"]["ignore"]),
            "highlight": text(&v["chat"]["highlight"], 80, ""),
            "commands": flag(&v["chat"]["commands"], false)
        },
        "clip": flag(&v["clip"], true),
        // Save the OBS replay with each moment.
        "replay": flag(&v["replay"], true),
        // Extra stream outputs seen in OBS (a vertical one, another platform): missed when they don't start.
        "outputs": v["outputs"].as_array().into_iter().flatten().filter(|o| o.as_str().is_some_and(|o| !o.is_empty())).take(12).map(|o| text(o, 120, "")).collect::<Vec<_>>(),
        "speech": speech(&v["speech"]),
        "announce": announce(&v["announce"]),
        "announced": announced(&v["announced"]),
        "latest": latest,
        "overlays": overlays,
        "moments": moments.into_iter().skip(skip).collect::<Vec<_>>()
    })
}

/// Objects merge, null removes a key, anything else replaces.
fn merge(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            for (k, v) in p {
                if v.is_null() {
                    b.remove(k);
                } else {
                    merge(b.entry(k.clone()).or_insert(Value::Null), v);
                }
            }
        }
        (b, p) => *b = p.clone(),
    }
}

impl Store {
    pub fn load(dir: &Path) -> Store {
        let file = dir.join("control.json");
        let data = match std::fs::read_to_string(&file) {
            Ok(raw) => serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
                let aside = dir.join(format!("control.broken-{}.json", crate::now()));
                crate::log::line(format!("control.json is damaged ({e}); kept as {}", aside.display()));
                let _ = std::fs::rename(&file, aside);
                Value::Null
            }),
            Err(_) => Value::Null,
        };
        Store { file, data: clean(&data) }
    }

    /// Memory changes only after the file was written.
    pub fn patch(&mut self, patch: &Value) -> std::io::Result<()> {
        let mut next = self.data.clone();
        merge(&mut next, patch);
        let next = clean(&next);
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&next).unwrap_or_default())?;
        std::fs::rename(&tmp, &self.file)?;
        self.data = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patches_merge_survive_a_reload_and_drop_unknown_fields() {
        let dir = std::env::temp_dir().join(format!("kc-store-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Store::load(&dir);
        s.patch(&json!({"presets":{"a":{"name":"League","title":"¡Hola! {game}","Kick":{"category":"LoL"},"evil":1}}})).unwrap();
        s.patch(&json!({"presets":{"b":{"name":"Chat"}},"overlays":{"chat":{"size":900}},"other":true})).unwrap();
        let mut s = Store::load(&dir);
        assert_eq!(s.data["presets"]["a"]["title"], "¡Hola! {game}");
        assert_eq!(s.data["presets"]["a"]["Kick"]["category"], "LoL");
        assert!(s.data["presets"]["a"].get("evil").is_none() && s.data.get("other").is_none());
        assert_eq!(s.data["overlays"]["chat"]["size"], 64);
        s.patch(&json!({"overlays":{"own":{"song":{"accent":"#ff0000","opacity":200,"font":"evil\"};x"},"nope":{}, "chat":{"accent":"red;}"}}}})).unwrap();
        let song = &s.data["overlays"]["own"]["song"];
        assert_eq!((&song["accent"], &song["opacity"], &song["font"], &song["radius"]), (&json!("#ff0000"), &json!(100), &json!("evilx"), &Value::Null));
        assert!(s.data["overlays"]["own"]["chat"]["accent"] == "" && s.data["overlays"]["own"].get("nope").is_none());
        s.patch(&json!({"overlays":{"own":{"song":{"opacity":null}}}})).unwrap();
        assert!(s.data["overlays"]["own"]["song"]["opacity"].is_null());
        assert_eq!(clean(&json!({"overlays":{"featured":{"align":"right"}}}))["overlays"]["own"]["featured"]["align"], "right");
        let old = clean(&json!({"overlays":{"lang":"es","own":{"poll":{"scale":120}}}}));
        assert!(old["overlays"]["lang"].is_null() && old["overlays"]["own"]["poll"]["lang"] == "es" && old["overlays"]["own"]["alert"]["lang"] == "es");
        s.patch(&json!({"overlays":{"own":{"poll":{"lang":"en"}}}})).unwrap();
        assert_eq!((&s.data["overlays"]["own"]["poll"]["lang"], &s.data["overlays"]["own"]["alert"]["lang"]), (&json!("en"), &json!("both")));
        let old = clean(&json!({"overlays":{"look":"pixel","own":{"song":{"look":"bubble"}}}}));
        assert!(old["overlays"]["look"].is_null() && old["overlays"]["own"]["song"]["look"] == "bubble" && old["overlays"]["own"]["chat"]["look"] == "pixel");
        s.patch(&json!({"overlays":{"own":{"song":{"look":"ticket"}}}})).unwrap();
        assert_eq!((&s.data["overlays"]["own"]["song"]["look"], &s.data["overlays"]["own"]["chat"]["look"]), (&json!("ticket"), &json!("studio")));
        s.patch(&json!({"overlays":{"clock":{"layout":"turns","hours":"13","every":1}}})).unwrap();
        assert_eq!(s.data["overlays"]["clock"], json!({ "layout": "turns", "hours": "24", "seconds": false, "date": false, "label": "", "every": 3 }));
        // The general style of before ends up in each overlay that had nothing of its own.
        let old = clean(&json!({"overlays":{"style":{"accent":"#112233","font":"consolas","opacity":40},"own":{"song":{"accent":"#ff0000"}}}}))["overlays"].take();
        assert_eq!((&old["own"]["song"]["accent"], &old["own"]["song"]["opacity"], &old["own"]["chat"]["accent"], &old["own"]["chat"]["font"]), (&json!("#ff0000"), &json!(40), &json!("#112233"), &json!("Consolas")));
        assert!(old["style"].is_null());
        s.patch(&json!({"presets":{"a":null}})).unwrap();
        assert!(s.data["presets"].get("a").is_none() && s.data["presets"].get("b").is_some());
        std::fs::write(dir.join("control.json"), "{oops").unwrap();
        assert_eq!(Store::load(&dir).data, clean(&Value::Null));
        assert!(std::fs::read_dir(&dir).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().starts_with("control.broken-")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn copies_parts_and_themes_keep_only_what_they_should() {
        let mut v = clean(&json!({"overlays":{"chat":{"limit":5},"goal":{"follow":{"value":7}},
            "copies":{"chat-k3x9":{"name":"Vertical","set":{"platform":"Kick","size":900,"evil":1,"ignore":["@Nightbot"," ",7,"ana"]}},"goal-abc":{"set":{"sub":{"show":true,"value":3}}},
                "topic-abc":{},"nope-abc":{},"chat":{},"chat-NO!":{},"chat-a-b":{}},
            "own":{"chat-k3x9":{"look":"pixel","width":9000,"parts":{"name":{"size":900,"color":"#00ff00"},"body":{"hide":false},"evil":{"size":2}},"css":".name{color:red}\n\u{0}"}, "chat-gone":{"look":"pixel"}},
            "themes":{"t1":{"name":"Mine","design":{"look":"ticket","align":"right","parts":{"name":{"hide":true}}}},"bad":4}}}));
        let o = v["overlays"].take();
        assert_eq!(o["copies"].as_object().unwrap().keys().collect::<Vec<_>>(), ["chat-k3x9", "goal-abc", "topic-abc"]);
        assert_eq!(o["copies"]["chat-k3x9"], json!({ "name": "Vertical", "set": { "platform": "Kick", "style": "cards", "size": 64, "limit": 5, "fade": 30, "delay": 0, "commands": false, "events": false, "ignore": ["Nightbot", "ana"], "pictures": "" } }));
        assert_eq!(o["copies"]["goal-abc"]["set"], json!({ "follow": { "show": true }, "sub": { "show": true }, "custom": { "show": false } }));
        let mine = &o["own"]["chat-k3x9"];
        assert_eq!((&mine["look"], &mine["width"], &mine["css"], &o["own"]["chat"]["look"]), (&json!("pixel"), &json!(4096), &json!(".name{color:red}\n"), &json!("studio")));
        assert_eq!(mine["parts"], json!({ "name": { "size": 300, "color": "#00ff00", "font": "", "weight": null, "space": null, "caps": "", "italic": "", "hide": false } }));
        assert!(o["own"].get("chat-gone").is_none());
        assert!(o["themes"]["t1"]["design"]["parts"]["name"]["hide"] == true && o["themes"]["t1"]["design"].get("align").is_none() && o["themes"].get("bad").is_none());
        assert_eq!([kind_of("chat"), kind_of("chat-k3x9"), kind_of("chat-"), kind_of("x-abc"), kind_of("chat-../a")], [Some("chat"), Some("chat"), None, None, None]);
        // Cleaning again changes nothing.
        let again = json!({ "overlays": o });
        assert_eq!(clean(&again)["overlays"], again["overlays"]);
    }
}
