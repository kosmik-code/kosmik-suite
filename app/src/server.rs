//! The window's own page and what it can ask for. Everything stays on this PC.

use crate::Suite;
use crate::moving;
use axum::body::Bytes;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use include_dir::{Dir, include_dir};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

static PUBLIC: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/public");

#[derive(Clone)]
pub struct App {
    pub suite: Arc<Suite>,
    pub port: u16,
    pub public_dir: Option<PathBuf>,
}

fn allowed(req: &Request, port: u16) -> bool {
    let text = |n: header::HeaderName| req.headers().get(n).and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
    let host = text(header::HOST);
    let known = host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}");
    let reading = req.method() == Method::GET || req.method() == Method::HEAD;
    known && (reading || text(header::ORIGIN) == format!("http://{host}"))
}

/// Only the window's page may connect or change anything. A website open in a browser can reach this
/// address too, but it can't fake the Host or Origin header.
async fn guard(State(app): State<App>, req: Request, next: Next) -> Response {
    if !allowed(&req, app.port) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("cross-origin-resource-policy", HeaderValue::from_static("same-origin"));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
        "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-src http://127.0.0.1:*; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
    ));
    res
}

async fn page(State(app): State<App>, req: Request) -> Response {
    let name = match req.uri().path().trim_start_matches('/') {
        "" => "index.html",
        n => n,
    };
    let mime = match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let built_in = PUBLIC.get_file(name).map(|f| f.contents()).or_else(|| kosmik_core::ui::file(name));
    let on_disk = built_in.and(app.public_dir).and_then(|d| std::fs::read(d.join(name)).ok()).map(Bytes::from);
    match on_disk.or(built_in.map(Bytes::from_static)) {
        Some(b) => ([(header::CONTENT_TYPE, mime)], b).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

fn refuse(code: &str) -> Response {
    let status = match code {
        "not_saved" | "move_failed" | "io" => StatusCode::INTERNAL_SERVER_ERROR,
        "invalid" | "unknown_action" | "needs_modifier" | "unsupported_key" | "in_use_here" => StatusCode::BAD_REQUEST,
        _ => StatusCode::CONFLICT,
    };
    (status, Json(json!({ "error": code }))).into_response()
}

/// The full state after a change, or why it was refused.
fn done<T>(app: &App, r: Result<T, &'static str>) -> Response {
    match r {
        Ok(_) => Json(app.suite.state()).into_response(),
        Err(code) => refuse(code),
    }
}

pub fn router(app: App) -> Router {
    type S = State<App>;
    Router::new()
        .route("/api/state", get(|State(a): S| async move { Json(a.suite.state()) }))
        .route("/api/settings", put(|State(a): S, Json(b): Json<Value>| async move { done(&a, a.suite.change(&b)) }))
        .route("/api/part", post(|State(a): S, Json(b): Json<Value>| async move {
            let id = b["id"].as_str().unwrap_or("").to_string();
            let r = match b["do"].as_str() {
                Some("restart") => Ok(()),
                Some("takeover") => {
                    let (old, part) = (a.suite.old.clone(), id.clone());
                    tokio::task::spawn_blocking(move || moving::take_over(&old, &part)).await.unwrap_or(Err("still_open"))
                }
                _ => Err("invalid"),
            };
            if r.is_ok() {
                a.suite.parts.restart(&id);
            }
            done(&a, r)
        }))
        .route("/api/obs", put(|State(a): S, Json(b): Json<Value>| async move {
            match a.suite.link.connection.save(&b, Duration::from_secs(4)).await {
                Ok(()) => done(&a, Ok(())),
                Err(fields) => (StatusCode::BAD_REQUEST, Json(json!({ "error": "invalid", "fields": fields }))).into_response(),
            }
        }))
        .route("/api/obs/reconnect", post(|State(a): S| async move {
            let _ = a.suite.link.ready().await;
            done(&a, Ok(()))
        }))
        .route("/api/hotkeys", put(|State(a): S, Json(b): Json<Value>| async move {
            let (Some(id), Some(key)) = (b["id"].as_str(), b["key"].as_str()) else { return refuse("invalid") };
            done(&a, a.suite.hotkeys.set(id, key))
        }))
        .route("/api/hotkeys/pause", post(|State(a): S, Json(b): Json<Value>| async move {
            a.suite.hotkeys.pause(b["paused"] == true);
            Json(json!({ "ok": true }))
        }))
        .route("/api/move", post(|State(a): S, Json(b): Json<Value>| async move {
            let r = a.suite.move_in(b["import"] == true, b["autostart"] == true, b["sure"] == true).await;
            done(&a, r)
        }))
        .route("/api/autostart", put(|State(a): S, Json(b): Json<Value>| async move {
            let r = a.suite.desktop().map(|d| d.set_autostart(b["on"] == true));
            done(&a, r.ok_or("no_desktop"))
        }))
        .route("/api/update", post(|State(a): S, Json(b): Json<Value>| async move {
            let install = b["do"] == "install";
            // Never in the middle of a stream: the parts and overlays go away while it installs.
            if install && b["sure"] != true {
                match a.suite.live().await {
                    Some(true) => return refuse("live"),
                    None => return refuse("live_unknown"),
                    Some(false) => {}
                }
            }
            let r = a.suite.desktop().map(|d| if install { d.install_update() } else { d.check_update() });
            done(&a, r.ok_or("no_desktop"))
        }))
        .route("/api/dirty", post(|State(a): S, Json(b): Json<Value>| async move {
            let parts = b["parts"].as_array().into_iter().flatten().filter_map(Value::as_str);
            a.suite.set_dirty(parts.filter(|p| crate::parts::PARTS.contains(p)).map(String::from).collect());
            Json(json!({ "ok": true }))
        }))
        .fallback(get(page))
        .layer(axum::extract::DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .with_state(app)
}
