//! Pages, the live socket and the actions docks can ask for. Everything stays on this PC.

use crate::hub::{Hub, Reply};
use crate::{ACTION_CODE, PUBLIC};
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use crate::store::kind_of;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

const IMAGES: &str = "https://cdn.7tv.app https://cdn.betterttv.net https://cdn.frankerfacez.com https://static-cdn.jtvnw.net https://yt3.ggpht.com https://yt3.googleusercontent.com https://fonts.gstatic.com https://files.kick.com https://images.kick.com";

#[derive(Clone)]
pub struct App {
    pub hub: Arc<Hub>,
    pub port: u16,
    pub public_dir: Option<PathBuf>,
    pub obs: Arc<crate::ObsLink>,
    /// One change in OBS at a time: two quick clicks must not add a source twice.
    pub obs_turn: Arc<tokio::sync::Mutex<()>>,
    pub announcer: Arc<crate::announce::Announcer>,
    /// Where Speaker.bot keeps its settings, when it is on this PC.
    pub speakerbot: crate::Finder,
}

/// Only pages served from here may connect or change anything. A website open in the browser can reach
/// this address too, but it can't fake the Host or Origin header.
async fn guard(State(app): State<App>, req: Request, next: Next) -> Response {
    let text = |h: &HeaderMap, n: header::HeaderName| h.get(n).and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
    let host = text(req.headers(), header::HOST);
    if host != format!("127.0.0.1:{}", app.port) && host != format!("localhost:{}", app.port) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let path = req.uri().path();
    let guarded = req.method() != Method::GET && req.method() != Method::HEAD || path == "/ws";
    if guarded && text(req.headers(), header::ORIGIN) != format!("http://{host}") {
        return StatusCode::FORBIDDEN.into_response();
    }
    // The suite's window shows these pages. Overlays also appear inside the settings page as a preview.
    let ancestors = kosmik_core::ui::frame_ancestors(path.starts_with("/overlay"));
    let csp = format!(
        "default-src 'self'; img-src 'self' {IMAGES}; style-src 'self' 'unsafe-inline'; connect-src 'self' ws://{host}; {ancestors}; base-uri 'none'; form-action 'none'"
    );
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("cross-origin-resource-policy", HeaderValue::from_static("same-origin"));
    if let Ok(v) = HeaderValue::from_str(&csp) {
        h.insert(header::CONTENT_SECURITY_POLICY, v);
    }
    res
}

fn file(app: &App, name: &str) -> Response {
    let mime = match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        Some("txt") => "text/plain; charset=utf-8",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let known = PUBLIC.get_file(name);
    let body = match (&app.public_dir, known) {
        (_, None) => None,
        (Some(dir), Some(_)) => std::fs::read(dir.join(name)).ok().map(Bytes::from),
        (None, Some(f)) => Some(Bytes::from_static(f.contents())),
    };
    match body.or_else(|| kosmik_core::ui::file(name).map(Bytes::from_static)) {
        Some(b) => ([(header::CONTENT_TYPE, mime)], b).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn page(State(app): State<App>, req: Request) -> Response {
    match req.uri().path() {
        "/" | "/dock" | "/dock/live" | "/dock/info" => file(&app, "index.html"),
        "/overlay" => file(&app, "overlay.html"),
        path if path.strip_prefix("/overlay/").is_some_and(|id| kind_of(id).is_some()) => file(&app, "overlay.html"),
        path => file(&app, path.trim_start_matches('/')),
    }
}

async fn socket(State(app): State<App>, req: axum::http::Uri, upgrade: WebSocketUpgrade) -> Response {
    let alerts = req.query() == Some("show=alert");
    let speech = req.query() == Some("show=speech");
    upgrade.max_message_size(1024).on_upgrade(move |ws| async move {
        if alerts {
            app.hub.alert_page(1);
        }
        if speech {
            app.hub.speech_page(1);
        }
        serve(app.hub.clone(), ws).await;
        if alerts {
            app.hub.alert_page(-1);
        }
        if speech {
            app.hub.speech_page(-1);
        }
    })
}
async fn serve(hub: Arc<Hub>, mut ws: WebSocket) {
    let (hello, mut changes) = hub.join();
    if ws.send(Message::Text(hello)).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            change = changes.recv() => match change {
                Ok(text) => if ws.send(Message::Text(text)).await.is_err() { return },
                // Too slow to keep up: closing makes the page reconnect and start from the full state.
                Err(_) => return,
            },
            got = ws.recv() => match got {
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return,
                _ => {}
            }
        }
    }
}

fn answer(r: Reply) -> Response {
    match r {
        Ok(v) => Json(v).into_response(),
        Err((code, why)) => (StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST), Json(json!({ "error": why }))).into_response(),
    }
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// Every font installed on this PC, by name. Works the same on Linux.
fn fonts() -> Vec<String> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let mut names: Vec<String> = db.faces().filter_map(|f| f.families.first()).map(|f| f.0.trim().to_string()).filter(|n| !n.is_empty() && !n.starts_with(['.', '@'])).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

/// The voices there are to choose from, and where sound can come out.
async fn voices(hub: &Hub) -> Value {
    let server = hub.speech_settings()["server"].as_str().unwrap_or("").to_string();
    let (pc, found, devices) = tokio::join!(
        crate::voices::on_pc(),
        async { if server.is_empty() { Ok(vec![]) } else { crate::voices::on_server(&server).await } },
        tokio::task::spawn_blocking(crate::voices::devices)
    );
    let error = found.as_ref().err().cloned();
    json!({ "pc": pc, "server": found.unwrap_or_default(), "error": error, "devices": devices.unwrap_or_default() })
}

pub fn router(app: App) -> Router {
    type S = State<App>;
    Router::new()
        .route("/ws", get(socket))
        .route("/Control.cs", get(|| async { ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], ACTION_CODE) }))
        .route("/api/health", get(|State(a): S| async move { Json(a.hub.health()) }))
        .route("/api/fonts", get(|| async { Json(tokio::task::spawn_blocking(fonts).await.unwrap_or_default()) }))
        .route("/api/art/{id}", get(|State(a): S, Path(id): Path<String>| async move {
            match a.hub.art(&id) {
                Some((mime, bytes)) => ([(header::CONTENT_TYPE, mime)], bytes).into_response(),
                None => StatusCode::NOT_FOUND.into_response(),
            }
        }))
        .route("/api/speech", get(|State(a): S| async move { Json(voices(&a.hub).await) }).post(|State(a): S, Json(b): Json<Value>| async move {
            answer(if text(&b, "do") == "import" { crate::compat::import(&a.hub, (a.speakerbot)().as_deref()).await } else { a.hub.speech(&b) })
        }))
        .route("/api/speech/{id}", get(|State(a): S, Path(id): Path<String>| async move {
            let Some(clip) = a.hub.clip(&id) else { return StatusCode::NOT_FOUND.into_response() };
            // Sent as it is made.
            let body = futures_util::stream::unfold((clip, 0usize, false), |(clip, at, over)| async move {
                if over {
                    return None;
                }
                let (bytes, end) = clip.until(|c| { let (b, end) = c.read(at); (end || !b.is_empty()).then_some((b, end)) }).await;
                let at = at + bytes.len();
                Some((Ok::<_, std::convert::Infallible>(Bytes::from(bytes)), (clip, at, end)))
            });
            ([(header::CONTENT_TYPE, "application/octet-stream")], axum::body::Body::from_stream(body)).into_response()
        }))
        .route("/api/announce", get(|State(a): S| async move { Json(a.announcer.preview().await) }).post(|State(a): S, Json(b): Json<Value>| async move { answer(a.announcer.act(&b).await) }))
        .route("/api/announce/shot", get(|State(a): S| async move {
            match a.announcer.shot().await {
                Some(picture) => ([(header::CONTENT_TYPE, "image/jpeg")], picture).into_response(),
                None => StatusCode::NOT_FOUND.into_response(),
            }
        }))
        .route("/api/settings", put(|State(a): S, Json(b): Json<Value>| async move {
            // Pages don't write the moments list themselves except to delete from it.
            answer(if b.is_object() { a.hub.patch(&b) } else { Err((400, "invalid")) })
        }))
        .route("/api/bot", post(|State(a): S, Json(b): Json<Value>| async move {
            answer(match text(&b, "do") {
                "refresh" => { a.hub.refresh(); Ok(json!({ "ok": true })) }
                "password" => a.hub.password(Some(text(&b, "password"))),
                "forget" => a.hub.password(None),
                _ => Err((400, "invalid")),
            })
        }))
        .route("/api/metadata", post(|State(a): S, Json(b): Json<Value>| async move {
            let known = matches!(text(&b, "operation"), "read" | "apply") && crate::store::PLATFORMS.contains(&text(&b, "platform"));
            answer(if known { Ok(a.hub.metadata(&b).await) } else { Err((400, "invalid")) })
        }))
        .route("/api/broadcast", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.choose_broadcast(text(&b, "id"))) }))
        .route("/api/send", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.send(&b).await) }))
        .route("/api/moderate", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.moderate(text(&b, "key"), text(&b, "act")).await) }))
        .route("/api/done", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.done(text(&b, "key"), b["done"] != false)) }))
        .route("/api/feature", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.feature(&b)) }))
        .route("/api/timer", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.timer(&b)) }))
        .route("/api/count", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.count(&b)) }))
        .route("/api/credits", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.credits(b["show"] == true)) }))
        .route("/api/alert", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.alert(&b)) }))
        .route("/api/poll", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.poll(&b)) }))
        .route("/api/obs", post(|State(a): S, Json(b): Json<Value>| async move {
            let _turn = a.obs_turn.lock().await;
            answer(match text(&b, "do") {
                "look" => crate::obs::look(&a.obs, a.port).await,
                "add" => crate::obs::add(&a.obs, a.port, &b).await,
                "resize" => crate::obs::resize(&a.obs, a.port, &b).await,
                "source" => crate::obs::source(&a.obs, a.port, &b).await,
                "seen" => crate::obs::seen(&a.obs, a.port, &b).await,
                "samples" if b["on"] == false => { a.hub.samples(false); Ok(json!({ "ok": true })) }
                "samples" => crate::obs::samples(&a.hub, &a.obs).await,
                _ => Err((400, "invalid")),
            })
        }))
        .route("/api/hide-chat", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.hide_chat(b["hidden"] == true)) }))
        .route("/api/handled", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.handled(&b["profile"])) }))
        .route("/api/output", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.output(&b)) }))
        .route("/api/moment", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.moment(text(&b, "note")).await) }))
        .route("/api/twitch", post(|State(a): S, Json(b): Json<Value>| async move { answer(a.hub.twitch(&b).await) }))
        .fallback(get(page))
        .layer(axum::extract::DefaultBodyLimit::max(256 * 1024))
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .with_state(app)
}
