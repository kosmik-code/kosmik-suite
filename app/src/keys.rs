//! The global hotkeys, registered with Windows once for every part.

use kosmik_core::{hotkeys, log};
use crate::text::say;
use kosmik_suite::Suite;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_notification::NotificationExt;

/// Registered right now, and what each one does.
type Bound = Arc<Mutex<Vec<(Shortcut, String)>>>;

/// Registers now, and again whenever a key or a part changes, or the window listens for a new one.
pub fn watch(app: &AppHandle, suite: &Arc<Suite>) -> tauri::Result<()> {
    let bound: Bound = Arc::default();
    let (b, s) = (bound.clone(), suite.clone());
    app.plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(move |app, shortcut, event| {
                if event.state() != ShortcutState::Pressed {
                    return;
                }
                let action = b.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(s, _)| s == shortcut).map(|(_, a)| a.clone());
                if let Some(a) = action {
                    run(app, &s, &a);
                }
            })
            .build(),
    )?;
    let hk = suite.hotkeys.clone();
    let (mut keys, mut paused) = (hk.keys_watch(), hk.paused_watch());
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            keys.borrow_and_update();
            paused.borrow_and_update();
            let (a, h, b) = (app.clone(), hk.clone(), bound.clone());
            // The plugin's hotkey window lives on the main thread.
            let _ = app.run_on_main_thread(move || bind(&a, &h, &b));
            tokio::select! {
                r = keys.changed() => if r.is_err() { return },
                r = paused.changed() => if r.is_err() { return },
            }
        }
    });
    Ok(())
}

fn bind(app: &AppHandle, hk: &hotkeys::Hotkeys, bound: &Bound) {
    let gs = app.global_shortcut();
    let mut b = bound.lock().unwrap_or_else(|e| e.into_inner());
    for (s, _) in b.drain(..) {
        let _ = gs.unregister(s);
    }
    for (id, key) in hk.to_register() {
        let Ok(s) = hotkeys::plugin_form(&key).parse::<Shortcut>() else {
            hk.set_error(&id, Some("unsupported_key"));
            continue;
        };
        match gs.register(s) {
            Ok(()) => {
                hk.set_error(&id, None);
                b.push((s, id));
            }
            Err(e) => {
                log::line(format!("hotkey {key} unavailable (another program uses it?): {e}"));
                hk.set_error(&id, Some("taken"));
            }
        }
    }
}

/// Nothing opens: the streamer may be in a game.
fn run(app: &AppHandle, suite: &Arc<Suite>, action: &str) {
    let h = suite.parts.handles();
    let (part, id) = action.split_once('.').unwrap_or((action, ""));
    match (part, id) {
        ("control", "moment") => if let Some(c) = h.control { moment(app, c.hub.clone()) },
        ("control", "speech_skip") => if let Some(c) = h.control { let _ = c.hub.speech(&serde_json::json!({ "do": "skip" })); },
        ("control", "speech_mute") => if let Some(c) = h.control { let _ = c.hub.speech(&serde_json::json!({ "do": "mute" })); },
        ("voice", "hide") => {
            if let Some(v) = h.voice {
                v.server.set_hidden(!v.server.hidden());
            }
        }
        ("layouts", id) => {
            let Some(c) = h.layouts.map(|l| l.controller.clone()) else { return };
            let id = id.to_string();
            tauri::async_runtime::spawn(async move {
                match id.as_str() {
                    "lock" => { c.toggle_lock().await; }
                    "next" => { c.lock_next().await; }
                    id => if let Some(layout) = id.strip_prefix(kosmik_layouts::LAYOUT_HOTKEY) { c.toggle_layout(layout).await; },
                }
            });
        }
        ("stagehand", id) => {
            let Some(p) = h.stagehand else { return };
            // A refusal is also kept for the Programs page.
            let r = match id {
                "start_everything" => p.engine.start_everything_noted().map_err(|e| format!("{e:?}")),
                "stop_all" => p.engine.stop_all().map(drop).map_err(|e| format!("{e:?}")),
                "next_profile" => p.config.next_profile().map(drop).map_err(|e| format!("{e:?}")),
                _ => Ok(()),
            };
            if let Err(e) = r {
                log::line(format!("hotkey {action}: {e}"));
            }
        }
        _ => {}
    }
}

/// The same as the Moment button, and a notification, because the page that would say so isn't in view.
fn moment(app: &AppHandle, hub: Arc<kosmik_control::hub::Hub>) {
    // Pressed twice to be sure is still one moment.
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
        return;
    }
    *last = Some(Instant::now());
    drop(last);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = hub.moment("").await;
        if let Err(e) = &result {
            log::line(format!("hotkey control.moment: {e:?}"));
        }
        if let Err(e) = app.notification().builder().title("Kosmik Suite").body(moment_text(result.ok().as_ref())).show() {
            log::line(format!("the moment could not be announced: {e}"));
        }
    });
}

/// None: not even saved here.
fn moment_text(result: Option<&Value>) -> String {
    let text = match result {
        None => say("The moment couldn't be saved.", "No se pudo guardar el momento."),
        Some(r) if r["marker"] == true && r["clip"].is_string() => say("Moment saved, with a Twitch marker and a clip.", "Momento guardado, con marcador y clip en Twitch."),
        Some(r) if r["marker"] == true => say("Moment saved, with a Twitch marker.", "Momento guardado, con marcador en Twitch."),
        Some(r) if r["clip"].is_string() => say("Moment saved, with a Twitch clip.", "Momento guardado, con clip en Twitch."),
        Some(_) => say("Moment saved, only here: Twitch didn't get the marker.", "Momento guardado, solo acá: Twitch no recibió el marcador."),
    };
    let replay = match result.and_then(|r| r["replay"].as_str()) {
        Some("saved") => say(" The OBS replay is saved too.", " También se guardó la repetición de OBS."),
        Some("off") => say(" No replay: OBS's replay buffer is off.", " Sin repetición: el búfer de repetición de OBS está apagado."),
        Some("unsure" | "failed") => say(" OBS didn't confirm the replay.", " OBS no confirmó la repetición."),
        _ => "",
    };
    format!("{text}{replay}")
}

#[test]
fn a_moment_says_what_it_really_did() {
    use serde_json::json;
    let says = |v: Value, what: &str| assert!(moment_text(Some(&v)).contains(what), "{v}");
    says(json!({ "marker": true, "clip": "https://clips.twitch.tv/x" }), "clip");
    says(json!({ "marker": true, "replay": "saved" }), "OBS");
    assert!(!moment_text(Some(&json!({ "marker": true, "replay": "closed" }))).contains("OBS"));
    assert_ne!(moment_text(Some(&json!({ "marker": true }))), moment_text(Some(&json!({ "clip": "https://clips.twitch.tv/x" }))));
    for failed in [json!({ "error": "disconnected" }), json!({ "marker": false })] {
        assert!(["only here", "solo acá"].iter().any(|t| moment_text(Some(&failed)).contains(t)));
    }
    assert!(["couldn't", "No se pudo"].iter().any(|t| moment_text(None).contains(t)));
}
