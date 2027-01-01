//! The window: the suite's own page in a WebView. Closing it hides it; after a while hidden it is
//! taken down, so nothing heavy stays loaded while a game runs.

use kosmik_core::log;
use kosmik_suite::Suite;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

const KEEP: Duration = Duration::from_secs(5 * 60);

/// Counts openings and closings, so only the last closing takes the window down.
#[derive(Default)]
pub struct Hidden {
    turn: AtomicU64,
    opening: Mutex<()>,
}

/// Shows the window, at one of its sections if given.
pub fn open(app: &AppHandle, section: Option<&'static str>) {
    let app = app.clone();
    // Not on the main thread: building a window from an event handler blocks for good on Windows.
    std::thread::spawn(move || {
        let state = app.state::<Hidden>();
        let _one = state.opening.lock().unwrap_or_else(|e| e.into_inner());
        state.turn.fetch_add(1, Ordering::SeqCst);
        if let Some(w) = app.get_webview_window("main") {
            if let Some(s) = section {
                let _ = w.eval(format!("location.hash = '#{s}'"));
            }
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
            return;
        }
        let suite = app.state::<Arc<Suite>>().inner().clone();
        let url = format!("{}/{}", suite.url, section.map(|s| format!("#{s}")).unwrap_or_default());
        if let Err(e) = build(&app, &suite, &url) {
            // No WebView2 on this PC: the same page works in the browser.
            log::line(format!("the window could not be opened: {e}"));
            let _ = app.opener().open_url(url, None::<&str>);
        }
    });
}

fn build(app: &AppHandle, suite: &Arc<Suite>, url: &str) -> tauri::Result<()> {
    let own = suite.url.clone();
    let (a, b) = (app.clone(), app.clone());
    let browser = |app: &AppHandle, url: &str| {
        if (url.starts_with("http://") || url.starts_with("https://"))
            && let Err(e) = app.opener().open_url(url, None::<&str>)
        {
            log::line(format!("{url} could not be opened in the browser: {e}"));
        }
    };
    let mut w = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url.parse().map_err(tauri::Error::InvalidUrl)?))
        .title("Kosmik Suite")
        .inner_size(1360.0, 860.0)
        .min_inner_size(720.0, 480.0)
        .center()
        .visible(false)
        // Pictures are dropped on the Voice page itself.
        .disable_drag_drop_handler()
        .on_navigation(move |to| {
            let ours = to.as_str().starts_with(&own) || to.scheme() == "about";
            if !ours {
                browser(&a, to.as_str());
            }
            ours
        })
        .on_new_window(move |to, _| {
            browser(&b, to.as_str());
            NewWindowResponse::Deny
        });
    if !suite.old.live {
        w = w.data_directory(suite.dir.join("webview"));
    }
    let w = w.build()?;
    place(&w, &suite.settings()["window"]);
    w.show()?;
    w.set_focus()
}

/// Back where it was, if that is still on a screen.
fn place(w: &WebviewWindow, saved: &Value) {
    let n = |k: &str| saved[k].as_i64().map(|v| v as i32);
    let (Some(x), Some(y), Some(width), Some(height)) = (n("x"), n("y"), n("width"), n("height")) else { return };
    let visible = w.available_monitors().unwrap_or_default().iter().any(|m| {
        let (p, s) = (m.position(), m.size());
        x + 100 < p.x + s.width as i32 && x + width - 100 > p.x && y >= p.y - 10 && y + 40 < p.y + s.height as i32
    });
    if visible && width > 300 && height > 200 {
        let _ = w.set_position(PhysicalPosition::new(x, y));
        let _ = w.set_size(PhysicalSize::new(width as u32, height as u32));
    }
    if saved["maximized"] == true {
        let _ = w.maximize();
    }
}

fn remember(w: &WebviewWindow, suite: &Suite) {
    let maximized = w.is_maximized().unwrap_or(false);
    // Keep the size it had before it was maximized.
    let mut place = if maximized { suite.settings()["window"].clone() } else { Value::Null };
    if let (false, Ok(false), Ok(p), Ok(s)) = (maximized, w.is_minimized(), w.outer_position(), w.inner_size()) {
        place = json!({ "x": p.x, "y": p.y, "width": s.width, "height": s.height });
    }
    if maximized && !place.is_object() {
        place = json!({});
    }
    if place.is_object() {
        place["maximized"] = json!(maximized);
        suite.remember_window(place);
    }
}

pub fn hide(app: &AppHandle) {
    let suite = app.state::<Arc<Suite>>().inner().clone();
    let Some(w) = app.get_webview_window("main") else { return };
    remember(&w, &suite);
    let _ = w.hide();
    let turn = app.state::<Hidden>().turn.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(KEEP).await;
            if app.state::<Hidden>().turn.load(Ordering::SeqCst) != turn {
                return;
            }
            // Edits that aren't saved live in the page: it stays until they are.
            if suite.dirty().is_empty() {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.destroy();
                }
                return;
            }
        }
    });
}
