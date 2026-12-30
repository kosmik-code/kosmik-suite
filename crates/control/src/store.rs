//! control.json: presets, overlay settings and saved moments. Every write goes through `clean`, so a
//! page can only store known fields of a sane size.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub const PLATFORMS: [&str; 3] = ["Twitch", "Kick", "YouTube"];
pub const SCREENS: [&str; 3] = ["starting", "brb", "ending"];
pub const OVERLAYS: [&str; 19] = [
    "chat", "featured", "poll", "song", "topic", "timer", "title", "uptime", "counter", "screen", "credits",
    "alert", "goal", "latest", "viewers", "links", "camera", "emotes", "clock",
];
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
/// Null or an empty text means "as the level above": an overlay follows the general style, that one its look.
fn style(v: &Value) -> Value {
    let size = |k: &str, min, max| if v[k].is_number() { number(&v[k], min, max, min) } else { Value::Null };
    json!({
        "accent": color(&v["accent"]), "panel": color(&v["panel"]), "opacity": size("opacity", 0, 100), "radius": size("radius", 0, 40),
        "font": choice(&v["font"], &["", "segoe", "bahnschrift", "consolas", "georgia", "trebuchet", "cambria", "impact"]),
        "frame": choice(&v["frame"], &["", "none", "outline", "shadow", "hard"]),
        "motion": choice(&v["motion"], &["", "off", "fade", "slide", "pop"])
    })
}

const LOOKS: [&str; 9] = ["studio", "daylight", "pixel", "print", "trackside", "bubble", "blueprint", "marquee", "ticket"];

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
    let mut own = Map::new();
    for kind in OVERLAYS {
        let o = &o["own"][kind];
        let mut s = style(o);
        // 0.2.0 kept this one elsewhere.
        let align = if kind == "featured" && o["align"].is_null() { &v["overlays"]["featured"]["align"] } else { &o["align"] };
        let sides: &[&str] = if ["screen", "credits"].contains(&kind) { &["center", "left", "right"] } else { &["left", "center", "right"] };
        s["align"] = choice(align, sides);
        s["scale"] = number(&o["scale"], 50, 200, 100);
        // Up to 0.2.0 one language was for all of them.
        let lang = if o["lang"].is_null() { &v["overlays"]["lang"] } else { &o["lang"] };
        s["lang"] = choice(lang, &["both", "es", "en"]);
        // Up to 0.2.2 one look was for all of them.
        let look = if o["look"].is_null() { &v["overlays"]["look"] } else { &o["look"] };
        s["look"] = choice(look, &LOOKS);
        own.insert(kind.into(), s);
    }
    let counters: Vec<Value> = o["counters"].as_array().into_iter().flatten().filter(|c| c["id"].as_str().is_some_and(|i| !i.is_empty() && i.len() <= 80)).take(6)
        .map(|c| json!({ "id": c["id"], "name": text(&c["name"], 40, ""), "value": number(&c["value"], 0, 99_999, 0), "show": flag(&c["show"], true) })).collect();
    let ignore: Vec<Value> = v["chat"]["ignore"].as_array().into_iter().flatten().take(200)
        .map(|s| text(s, 60, "")).filter(|s| s != "").collect();
    let moments: Vec<Value> = v["moments"].as_array().into_iter().flatten().filter(|m| m["at"].is_i64()).map(|m| json!({
        "at": m["at"], "offset": m["offset"].as_i64(), "note": text(&m["note"], 140, ""), "game": text(&m["game"], 140, ""),
        "marker": flag(&m["marker"], false), "clip": text(&m["clip"], 300, "")
    })).collect();
    let skip = moments.len().saturating_sub(200);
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
    // Who came last, kept between streams.
    let mut latest = Map::new();
    for id in LATEST {
        let l = &v["latest"][id];
        latest.insert(id.into(), if l["author"].as_str().is_some_and(|a| !a.is_empty()) {
            json!({ "author": text(&l["author"], 80, ""), "source": text(&l["source"], 40, ""), "type": text(&l["type"], 20, ""),
                "count": l["count"].as_i64(), "amount": text(&l["amount"], 40, ""), "userId": text(&l["userId"], 80, ""), "login": text(&l["login"], 80, "") })
        } else { Value::Null });
    }
    json!({
        "version": 1,
        "bot": { "host": text(&v["bot"]["host"], 120, "127.0.0.1"), "port": number(&v["bot"]["port"], 1, 65535, 8081) },
        "preset": text(&v["preset"], 80, "manual"),
        "presets": presets,
        "chat": {
            "ignore": ignore,
            "highlight": text(&v["chat"]["highlight"], 80, ""),
            "commands": flag(&v["chat"]["commands"], false)
        },
        "clip": flag(&v["clip"], true),
        "latest": latest,
        "overlays": {
            "featured": {
                "seconds": number(&o["featured"]["seconds"], 0, 120, 12), "layout": choice(&o["featured"]["layout"], &["card", "bar"])
            },
            "poll": { "layout": choice(&o["poll"]["layout"], &["card", "wide"]) },
            "counter": { "layout": choice(&o["counter"]["layout"], &["row", "column", "versus"]) },
            "screen": { "layout": choice(&o["screen"]["layout"], &["card", "split"]) },
            "credits": { "layout": choice(&o["credits"]["layout"], &["roll", "pages"]) },
            "style": style(&o["style"]),
            "own": own,
            "song": {
                "layout": choice(&o["song"]["layout"], &["card", "compact", "cover"]),
                "progress": flag(&o["song"]["progress"], true), "tint": flag(&o["song"]["tint"], false),
                "paused": choice(&o["song"]["paused"], &["hide", "keep"]),
                "seconds": number(&o["song"]["seconds"], 0, 120, 0), "any": flag(&o["song"]["any"], false)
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
            "counters": counters,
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
            "chat": {
                "style": choice(&o["chat"]["style"], &["cards", "plain", "rows"]),
                "size": number(&o["chat"]["size"], 12, 64, 28), "limit": number(&o["chat"]["limit"], 1, 50, 8),
                "fade": number(&o["chat"]["fade"], 0, 300, 30), "delay": number(&o["chat"]["delay"], 0, 10, 0),
                "commands": flag(&o["chat"]["commands"], false), "events": flag(&o["chat"]["events"], false)
            },
            "screens": screens
        },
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
        s.patch(&json!({"overlays":{"own":{"song":{"accent":"#ff0000","opacity":200,"font":"evil"},"nope":{}},"style":{"accent":"red;}"}}})).unwrap();
        let song = &s.data["overlays"]["own"]["song"];
        assert_eq!((&song["accent"], &song["opacity"], &song["font"], &song["radius"]), (&json!("#ff0000"), &json!(100), &json!(""), &Value::Null));
        assert!(s.data["overlays"]["style"]["accent"] == "" && s.data["overlays"]["own"].get("nope").is_none());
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
        s.patch(&json!({"presets":{"a":null}})).unwrap();
        assert!(s.data["presets"].get("a").is_none() && s.data["presets"].get("b").is_some());
        std::fs::write(dir.join("control.json"), "{oops").unwrap();
        assert_eq!(Store::load(&dir).data, clean(&Value::Null));
        assert!(std::fs::read_dir(&dir).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().starts_with("control.broken-")));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
