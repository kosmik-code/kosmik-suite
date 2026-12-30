//! Every global hotkey of the suite: which key combination does what, saved in one hotkeys.json. The
//! app registers them with Windows; this module keeps the choice, checks it (one combination does one
//! thing, whichever part it belongs to), and holds what Windows said about it, for the pages to show.
//! An action is "<part>.<id>" ("voice.hide"). Each part sees only its own, without the prefix (`Scope`).

use crate::files::{read_json, write_json_atomic};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;

/// Something a hotkey can do, and its key combination out of the box.
pub struct Action {
    pub id: &'static str,
    pub default: &'static str,
}

/// "Ctrl+Alt+Shift+H" style, case and spacing free. Ok("") = no hotkey. Errors are codes the page
/// shows a message for: "needs_modifier" (a plain key or Shift+key would fire while typing),
/// "unsupported_key" (only A-Z, 0-9 and F1-F24).
pub fn normalize(input: &str) -> Result<String, &'static str> {
    let input = input.trim();
    if input.is_empty() {
        return Ok(String::new());
    }
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    let mut key: Option<String> = None;
    for part in input.split('+').map(str::trim) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" => alt = true,
            "shift" => shift = true,
            k => {
                if key.is_some() {
                    return Err("unsupported_key");
                }
                key = Some(key_name(k).ok_or("unsupported_key")?);
            }
        }
    }
    let key = key.ok_or("unsupported_key")?;
    // F13-F24 exist only for macro pads and Stream Decks, so they may go alone.
    let spare = key.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| n >= 13);
    if !(ctrl || alt || spare) {
        return Err("needs_modifier");
    }
    let mut out: Vec<&str> = Vec::new();
    if ctrl {
        out.push("Ctrl");
    }
    if alt {
        out.push("Alt");
    }
    if shift {
        out.push("Shift");
    }
    out.push(&key);
    Ok(out.join("+"))
}

fn key_name(k: &str) -> Option<String> {
    let mut chars = k.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase().to_string()),
        (Some('f'), Some(_)) => k[1..].parse::<u8>().ok().filter(|n| (1..=24).contains(n)).map(|n| format!("F{n}")),
        _ => None,
    }
}

/// The form the global-shortcut plugin parses: "ctrl+alt+shift+KeyH".
pub fn plugin_form(canonical: &str) -> String {
    canonical
        .split('+')
        .map(|p| match p {
            "Ctrl" => "ctrl".to_string(),
            "Alt" => "alt".to_string(),
            "Shift" => "shift".to_string(),
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_digit() => format!("Digit{k}"),
            k if k.len() == 1 => format!("Key{k}"),
            k => k.to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

pub struct Hotkeys {
    file: PathBuf,
    /// (id, key out of the box), always there.
    actions: Vec<(String, &'static str)>,
    /// Actions that come and go (one per layout): (id, label for the page), no hotkey out of the box.
    extra: Mutex<Vec<(String, String)>>,
    /// (action id, key combination or "" for none): `actions` in order, then `extra`.
    keys: watch::Sender<Vec<(String, String)>>,
    /// Parts that are switched off: their hotkeys are kept but not registered.
    off: Mutex<Vec<String>>,
    /// Action id -> why Windows refused it ("taken").
    errors: Mutex<Map<String, Value>>,
    /// While a page waits for a new combination, nothing is registered (so even the current one
    /// reaches the page). Ends by itself after `pause_limit` in case the page goes away.
    paused: watch::Sender<bool>,
    pause_gen: AtomicU64,
    pause_limit: Duration,
    /// Bumped whenever anything the pages show changes.
    changed: watch::Sender<u64>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn free(keys: &[(String, String)], key: String) -> String {
    if !key.is_empty() && keys.iter().any(|(_, k)| *k == key) { String::new() } else { key }
}

/// The keys of the fixed actions: the saved ones, else their default unless another action has it.
fn first_keys(actions: &[(String, &'static str)], saved: &Value) -> Vec<(String, String)> {
    let chosen: Vec<Option<String>> = actions.iter().map(|(id, _)| saved.get(id).and_then(Value::as_str).and_then(|k| normalize(k).ok())).collect();
    let mut keys: Vec<(String, String)> = Vec::new();
    for ((id, default), key) in actions.iter().zip(&chosen) {
        let key = match key {
            Some(k) => free(&keys, k.clone()),
            None if chosen.iter().flatten().any(|k| k == default) => String::new(),
            None => free(&keys, default.to_string()),
        };
        keys.push((id.clone(), key));
    }
    keys
}

impl Hotkeys {
    /// Reads hotkeys.json. Missing or unusable entries get their default, unless another action has it.
    pub fn load(dir: &Path, parts: &[(&str, &'static [Action])]) -> Arc<Hotkeys> {
        let file = dir.join("hotkeys.json");
        let saved = read_json(&file);
        let actions: Vec<(String, &'static str)> = parts.iter().flat_map(|(part, list)| list.iter().map(move |a| (format!("{part}.{}", a.id), a.default))).collect();
        let keys = first_keys(&actions, &saved);
        Arc::new(Hotkeys {
            file,
            actions,
            extra: Mutex::new(Vec::new()),
            keys: watch::channel(keys).0,
            off: Mutex::new(Vec::new()),
            errors: Mutex::new(Map::new()),
            paused: watch::channel(false).0,
            pause_gen: AtomicU64::new(0),
            pause_limit: Duration::from_secs(30),
            changed: watch::channel(0).0,
        })
    }

    /// Reads hotkeys.json again, after the old programs' keys were brought in.
    pub fn reload(&self) {
        lock(&self.extra).clear();
        lock(&self.errors).clear();
        self.keys.send_replace(first_keys(&self.actions, &read_json(&self.file)));
        self.changed.send_modify(|n| *n += 1);
    }

    /// One part's own hotkeys.
    pub fn scope(self: &Arc<Self>, part: &'static str) -> Scope {
        Scope { all: self.clone(), part }
    }

    pub fn keys(&self) -> Vec<(String, String)> {
        self.keys.borrow().clone()
    }

    /// The ones to register with Windows: every part that is on, nothing while a page is listening.
    pub fn to_register(&self) -> Vec<(String, String)> {
        if self.paused() {
            return Vec::new();
        }
        let off = lock(&self.off).clone();
        self.keys().into_iter().filter(|(id, key)| !key.is_empty() && !off.iter().any(|p| id.split('.').next() == Some(p))).collect()
    }

    /// Switches a part's hotkeys on or off, without forgetting them.
    pub fn enable(&self, part: &str, on: bool) {
        let mut off = lock(&self.off);
        if on == !off.iter().any(|p| p == part) {
            return;
        }
        if on { off.retain(|p| p != part) } else { off.push(part.into()) }
        drop(off);
        self.keys.send_modify(|_| {});
    }

    /// The key combination for an action ("" = none).
    pub fn key(&self, id: &str) -> String {
        self.keys.borrow().iter().find(|(a, _)| a == id).map(|(_, k)| k.clone()).unwrap_or_default()
    }

    pub fn keys_watch(&self) -> watch::Receiver<Vec<(String, String)>> {
        self.keys.subscribe()
    }

    pub fn paused_watch(&self) -> watch::Receiver<bool> {
        self.paused.subscribe()
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    /// Replaces one part's actions that come and go: (id, label). Their keys come from hotkeys.json;
    /// ones that go away lose theirs (the file keeps them until the next change).
    fn set_extra(&self, prefix: &str, extra: Vec<(String, String)>) {
        let mut current = lock(&self.extra);
        let mut wanted: Vec<(String, String)> = current.iter().filter(|(id, _)| !id.starts_with(prefix)).cloned().collect();
        wanted.extend(extra);
        if *current == wanted {
            return;
        }
        let saved = read_json(&self.file);
        let old = self.keys();
        let mut next: Vec<(String, String)> = old.iter().filter(|(id, _)| self.actions.iter().any(|(a, _)| a == id)).cloned().collect();
        for (id, _) in &wanted {
            let key = old
                .iter()
                .find(|(a, _)| a == id)
                .map(|(_, k)| k.clone())
                .or_else(|| saved.get(id).and_then(Value::as_str).and_then(|k| normalize(k).ok()))
                .unwrap_or_default();
            // A key another action took meanwhile stays with that one.
            next.push((id.clone(), free(&next, key)));
        }
        *current = wanted;
        drop(current);
        lock(&self.errors).retain(|id, _| next.iter().any(|(a, _)| a == id));
        self.keys.send_replace(next);
        self.changed.send_modify(|n| *n += 1);
    }

    /// Changes one action's key ("" = none) and saves. Errors: "unknown_action", "needs_modifier",
    /// "unsupported_key", "in_use_here" (another action of the suite has it), "io".
    pub fn set(&self, id: &str, key: &str) -> Result<String, &'static str> {
        let key = normalize(key)?;
        let mut next = self.keys();
        if !next.iter().any(|(a, _)| a == id) {
            return Err("unknown_action");
        }
        if !key.is_empty() && next.iter().any(|(a, k)| a != id && *k == key) {
            return Err("in_use_here");
        }
        for (a, k) in next.iter_mut() {
            if a == id {
                *k = key.clone();
            }
        }
        // Keys of a part that isn't running now stay in the file.
        let mut doc = read_json(&self.file).as_object().cloned().unwrap_or_default();
        let off = lock(&self.off).clone();
        doc.retain(|a, _| off.iter().any(|p| a.split('.').next() == Some(p)));
        doc.extend(next.iter().map(|(a, k)| (a.clone(), json!(k))));
        write_json_atomic(&self.file, &Value::Object(doc)).map_err(|_| "io")?;
        lock(&self.errors).remove(id);
        self.keys.send_replace(next);
        self.changed.send_modify(|n| *n += 1);
        Ok(key)
    }

    /// What Windows said when the app registered it (None = fine).
    pub fn set_error(&self, id: &str, error: Option<&'static str>) {
        let mut errors = lock(&self.errors);
        let before = errors.get(id).cloned();
        match error {
            Some(e) => errors.insert(id.to_string(), json!(e)),
            None => errors.remove(id),
        };
        if errors.get(id) != before.as_ref() {
            drop(errors);
            self.changed.send_modify(|n| *n += 1);
        }
    }

    /// For the pages: [{ id, key, default, error }] in action order, then the extra ones with their
    /// `label` (and "" as default).
    pub fn view(&self) -> Value {
        let errors = lock(&self.errors).clone();
        let error = |id: &str| errors.get(id).cloned().unwrap_or(Value::Null);
        let fixed = self.actions.iter().map(|(id, default)| json!({ "id": id, "key": self.key(id), "default": default, "error": error(id) }));
        let extra = lock(&self.extra).clone();
        let extra = extra.iter().map(|(id, label)| json!({ "id": id, "key": self.key(id), "default": "", "label": label, "error": error(id) }));
        Value::Array(fixed.chain(extra).collect())
    }

    pub fn paused(&self) -> bool {
        *self.paused.borrow()
    }

    /// Pause while a page waits for a new combination; resumes by itself after a while.
    pub fn pause(self: &Arc<Self>, on: bool) {
        let g = self.pause_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.paused.send_if_modified(|p| std::mem::replace(p, on) != on);
        if on {
            let me = Arc::downgrade(self);
            let limit = self.pause_limit;
            // A plain thread: the part that asked may be stopped before the time is up.
            std::thread::spawn(move || {
                std::thread::sleep(limit);
                if let Some(me) = me.upgrade() {
                    if me.pause_gen.load(Ordering::SeqCst) == g {
                        me.paused.send_replace(false);
                    }
                }
            });
        }
    }

    #[cfg(test)]
    fn with_pause_limit(mut self: Arc<Self>, limit: Duration) -> Arc<Self> {
        Arc::get_mut(&mut self).expect("not shared yet").pause_limit = limit;
        self
    }
}

/// The hotkeys of one part, under their short ids ("hide").
#[derive(Clone)]
pub struct Scope {
    all: Arc<Hotkeys>,
    part: &'static str,
}

impl Scope {
    fn prefix(&self) -> String {
        format!("{}.", self.part)
    }

    pub fn view(&self) -> Value {
        let prefix = self.prefix();
        let mut list = match self.all.view() {
            Value::Array(list) => list,
            _ => Vec::new(),
        };
        list.retain_mut(|k| match k["id"].as_str().and_then(|id| id.strip_prefix(&prefix)).map(String::from) {
            Some(id) => {
                k["id"] = json!(id);
                true
            }
            None => false,
        });
        Value::Array(list)
    }

    pub fn key(&self, id: &str) -> String {
        self.all.key(&(self.prefix() + id))
    }

    pub fn set(&self, id: &str, key: &str) -> Result<String, &'static str> {
        self.all.set(&(self.prefix() + id), key)
    }

    pub fn set_extra(&self, extra: Vec<(String, String)>) {
        let prefix = self.prefix();
        self.all.set_extra(&prefix, extra.into_iter().map(|(id, label)| (format!("{prefix}{id}"), label)).collect());
    }

    pub fn pause(&self, on: bool) {
        self.all.pause(on);
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.all.changes()
    }

    /// The whole list, for tests and for the app.
    pub fn all(&self) -> &Arc<Hotkeys> {
        &self.all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static ACTIONS: [Action; 2] = [Action { id: "hide", default: "Ctrl+Alt+Shift+H" }, Action { id: "next", default: "Ctrl+Alt+Shift+N" }];
    static PARTS: [(&str, &[Action]); 1] = [("a", &ACTIONS)];

    #[test]
    fn normalizes_and_refuses_keys_that_would_fire_while_typing() {
        assert_eq!(normalize(" shift + ctrl+alt+h "), Ok("Ctrl+Alt+Shift+H".into()));
        assert_eq!(normalize("control+F5"), Ok("Ctrl+F5".into()));
        assert_eq!(normalize("alt+7"), Ok("Alt+7".into()));
        assert_eq!(normalize("F13"), Ok("F13".into()), "macro-pad keys may go alone");
        assert_eq!(normalize(""), Ok(String::new()));
        assert_eq!(normalize("H"), Err("needs_modifier"));
        assert_eq!(normalize("Shift+H"), Err("needs_modifier"));
        assert_eq!(normalize("F5"), Err("needs_modifier"));
        assert_eq!(normalize("Ctrl+Space"), Err("unsupported_key"));
        assert_eq!(normalize("Ctrl+F25"), Err("unsupported_key"));
        assert_eq!(normalize("Ctrl+A+B"), Err("unsupported_key"));
        assert_eq!(normalize("Ctrl+Alt"), Err("unsupported_key"));
        assert_eq!(plugin_form("Ctrl+Alt+Shift+H"), "ctrl+alt+shift+KeyH");
        assert_eq!(plugin_form("Alt+7"), "alt+Digit7");
        assert_eq!(plugin_form("F13"), "F13");
        for k in ["Ctrl+Alt+Shift+H", "Alt+7", "Ctrl+F5", "F13", "Ctrl+Shift+Z", "Alt+0", "Ctrl+F24"] {
            let s: tauri_plugin_global_shortcut::Shortcut = plugin_form(k).parse().unwrap_or_else(|e| panic!("{k}: {e}"));
            assert_eq!(s, plugin_form(&normalize(k).unwrap()).parse().unwrap());
        }
    }

    #[test]
    fn defaults_saved_choices_and_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("hotkeys.json"), r#"{ "a.hide": "alt+F9", "a.next": "nonsense" }"#).unwrap();
        let hk = Hotkeys::load(dir.path(), &PARTS);
        assert_eq!(hk.keys(), vec![("a.hide".into(), "Alt+F9".into()), ("a.next".into(), "Ctrl+Alt+Shift+N".into())], "unusable entries fall back to the default");

        let changes = hk.changes();
        assert_eq!(hk.set("a.next", "Alt+F9"), Err("in_use_here"));
        assert_eq!(hk.set("a.next", "Shift+N"), Err("needs_modifier"));
        assert_eq!(hk.set("a.nope", "Alt+1"), Err("unknown_action"));
        assert!(!changes.has_changed().unwrap(), "refused changes change nothing");
        hk.set_error("a.hide", Some("taken"));
        assert_eq!(hk.view()[0]["error"], "taken");
        assert_eq!(hk.set("a.hide", ""), Ok(String::new()), "off");
        assert_eq!(hk.view()[0], json!({ "id": "a.hide", "key": "", "default": "Ctrl+Alt+Shift+H", "error": null }), "a new choice clears the old error");
        assert!(changes.has_changed().unwrap());

        let again = Hotkeys::load(dir.path(), &PARTS);
        assert_eq!(again.key("a.hide"), "", "turned off stays off after a restart");
        assert_eq!(again.key("a.next"), "Ctrl+Alt+Shift+N");
    }

    #[test]
    fn extra_actions_come_and_go_with_their_saved_keys() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("hotkeys.json"), r#"{ "a.hide": "Alt+1", "a.layout:a": "alt+2", "a.layout:b": "Alt+1" }"#).unwrap();
        let hk = Hotkeys::load(dir.path(), &PARTS);
        assert_eq!(hk.set("a.layout:a", "Alt+3"), Err("unknown_action"), "not an action until it is listed");
        hk.scope("a").set_extra(vec![("layout:a".into(), "A".into()), ("layout:b".into(), "B".into())]);
        assert_eq!(hk.key("a.layout:a"), "Alt+2", "its saved key comes back");
        assert_eq!(hk.key("a.layout:b"), "", "a key another action has stays with that one");
        assert_eq!(hk.view()[2], json!({ "id": "a.layout:a", "key": "Alt+2", "default": "", "label": "A", "error": null }));
        assert_eq!(hk.set("a.layout:b", "Alt+2"), Err("in_use_here"));
        assert_eq!(hk.set("a.layout:b", "Alt+4"), Ok("Alt+4".into()));
        hk.scope("a").set_extra(vec![("layout:b".into(), "B".into())]);
        assert_eq!(hk.keys().iter().map(|(a, _)| a.as_str()).collect::<Vec<_>>(), ["a.hide", "a.next", "a.layout:b"]);
        assert_eq!(hk.set("a.layout:a", "Alt+3"), Err("unknown_action"), "gone with its layout");
        let again = Hotkeys::load(dir.path(), &PARTS);
        again.scope("a").set_extra(vec![("layout:b".into(), "B".into())]);
        assert_eq!(again.key("a.layout:b"), "Alt+4", "kept after a restart");
    }

    #[tokio::test]
    async fn a_pause_ends_by_itself_if_the_page_goes_away() {
        let dir = tempfile::tempdir().unwrap();
        let hk = Hotkeys::load(dir.path(), &PARTS).with_pause_limit(Duration::from_millis(80));
        hk.pause(true);
        assert!(hk.paused());
        tokio::time::sleep(Duration::from_millis(40)).await;
        hk.pause(true); // still capturing: the clock starts again
        tokio::time::sleep(Duration::from_millis(60)).await;
        assert!(hk.paused());
        tokio::time::sleep(Duration::from_millis(60)).await;
        assert!(!hk.paused());
        hk.pause(true);
        hk.pause(false);
        assert!(!hk.paused());
    }

    #[test]
    fn parts_share_one_list_without_taking_each_others_keys() {
        static OTHER: [Action; 2] = [Action { id: "go", default: "Alt+F9" }, Action { id: "stop", default: "Ctrl+Alt+Shift+N" }];
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("hotkeys.json"), r#"{ "a.hide": "Alt+F9" }"#).unwrap();
        let hk = Hotkeys::load(dir.path(), &[("a", &ACTIONS), ("b", &OTHER)]);
        assert_eq!(hk.key("b.go"), "", "a chosen key wins over another action's default");
        assert_eq!(hk.key("b.stop"), "", "two equal defaults: the first keeps it");
        let (a, b) = (hk.scope("a"), hk.scope("b"));
        assert_eq!(b.set("go", "Alt+F9"), Err("in_use_here"));
        assert_eq!(b.set("go", "Alt+F8"), Ok("Alt+F8".into()));
        assert_eq!(b.view(), json!([{ "id": "go", "key": "Alt+F8", "default": "Alt+F9", "error": null }, { "id": "stop", "key": "", "default": "Ctrl+Alt+Shift+N", "error": null }]));
        a.set_extra(vec![("layout:x".into(), "X".into())]);
        assert_eq!(b.view().as_array().unwrap().len(), 2);
        assert_eq!(a.set("layout:x", "Alt+7"), Ok("Alt+7".into()));

        hk.enable("a", false);
        assert_eq!(hk.to_register(), [("b.go".to_string(), "Alt+F8".to_string())]);
        a.set_extra(vec![]);
        assert_eq!(b.set("stop", "Alt+F7"), Ok("Alt+F7".into()));
        hk.enable("a", true);
        a.set_extra(vec![("layout:x".into(), "X".into())]);
        assert_eq!(a.key("layout:x"), "Alt+7", "kept while its part was off");
        hk.pause(true);
        assert!(hk.to_register().is_empty());
    }
}
