//! control.json: presets, overlay settings and saved moments. Every write goes through `clean`, so a
//! page can only store known fields of a sane size.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub const PLATFORMS: [&str; 3] = ["Twitch", "Kick", "YouTube"];
pub const SCREENS: [&str; 3] = ["starting", "brb", "ending"];
pub const OVERLAYS: [&str; 11] = ["chat", "featured", "poll", "song", "topic", "timer", "title", "uptime", "counter", "screen", "credits"];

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
/// Null or an empty text means "as the level above": an overlay follows the general style, that one the look.
fn style(v: &Value) -> Value {
    let size = |k: &str, min, max| if v[k].is_number() { number(&v[k], min, max, min) } else { Value::Null };
    json!({
        "accent": color(&v["accent"]), "panel": color(&v["panel"]), "opacity": size("opacity", 0, 100), "radius": size("radius", 0, 40),
        "font": choice(&v["font"], &["", "segoe", "bahnschrift", "consolas", "georgia"]),
        "frame": choice(&v["frame"], &["", "none", "outline", "shadow", "hard"]),
        "motion": choice(&v["motion"], &["", "off", "fade", "slide", "pop"])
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
    let mut own = Map::new();
    for kind in OVERLAYS {
        let o = &o["own"][kind];
        let mut s = style(o);
        // 0.2.0 kept this one elsewhere.
        let align = if kind == "featured" && o["align"].is_null() { &v["overlays"]["featured"]["align"] } else { &o["align"] };
        let sides: &[&str] = if ["screen", "credits"].contains(&kind) { &["center", "left", "right"] } else { &["left", "center", "right"] };
        s["align"] = choice(align, sides);
        s["scale"] = number(&o["scale"], 50, 200, 100);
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
        "overlays": {
            "look": choice(&o["look"], &["studio", "daylight", "pixel", "print", "trackside"]),
            "lang": choice(&o["lang"], &["both", "es", "en"]),
            "featured": {
                "seconds": number(&o["featured"]["seconds"], 0, 120, 12)
            },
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
            "counters": counters,
            "chat": {
                "style": choice(&o["chat"]["style"], &["cards", "plain"]),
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
        s.patch(&json!({"presets":{"a":null}})).unwrap();
        assert!(s.data["presets"].get("a").is_none() && s.data["presets"].get("b").is_some());
        std::fs::write(dir.join("control.json"), "{oops").unwrap();
        assert_eq!(Store::load(&dir).data, clean(&Value::Null));
        assert!(std::fs::read_dir(&dir).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().starts_with("control.broken-")));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
