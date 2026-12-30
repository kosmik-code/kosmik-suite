//! The global hotkeys, registered with Windows once for every part.

use kosmik_core::{hotkeys, log};
use kosmik_suite::Suite;
use std::sync::{Arc, Mutex};
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Registered right now, and what each one does.
type Bound = Arc<Mutex<Vec<(Shortcut, String)>>>;

/// Registers now, and again whenever a key or a part changes, or the window listens for a new one.
pub fn watch(app: &AppHandle, suite: &Arc<Suite>) -> tauri::Result<()> {
    let bound: Bound = Arc::default();
    let (b, s) = (bound.clone(), suite.clone());
    app.plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(move |_app, shortcut, event| {
                if event.state() != ShortcutState::Pressed {
                    return;
                }
                let action = b.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(s, _)| s == shortcut).map(|(_, a)| a.clone());
                if let Some(a) = action {
                    run(&s, &a);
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
fn run(suite: &Arc<Suite>, action: &str) {
    let h = suite.parts.handles();
    let (part, id) = action.split_once('.').unwrap_or((action, ""));
    match (part, id) {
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
