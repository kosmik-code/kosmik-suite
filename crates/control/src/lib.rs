//! Stream (Control): the Streamer.bot connection, the state docks and overlays share, and the
//! local web server. The suite starts it with `start`.

pub mod announce;
pub mod bot;
pub mod compat;
pub mod events;
pub mod hub;
pub mod media;
pub mod obs;
pub mod secrets;
pub mod server;
pub mod speech;
pub mod store;
pub mod voices;

pub(crate) use kosmik_core::log;
pub use kosmik_core::{hotkeys, link::ObsLink};

use include_dir::{Dir, include_dir};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub static PUBLIC: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/public");
pub const ACTION_CODE: &str = include_str!("../streamerbot/Control.cs");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_PORT: u16 = 7450;
/// What the global hotkeys can do. No key out of the box: a new one could clash with a game's.
pub static HOTKEYS: [hotkeys::Action; 3] = [hotkeys::Action { id: "moment", default: "" }, hotkeys::Action { id: "speech_skip", default: "" }, hotkeys::Action { id: "speech_mute", default: "" }];
/// Changes with every start. An open page or OBS source reloads itself when it sees a new one.
pub static BUILD: LazyLock<String> = LazyLock::new(|| format!("{VERSION}-{}", now()));

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Looks for a folder when it is asked.
pub type Finder = Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>;

pub struct Options {
    pub port: u16,
    pub data_dir: PathBuf,
    /// Serve pages from this folder instead of the built-in copy (development).
    pub public_dir: Option<PathBuf>,
    /// Fixed addresses for this run (development and tests).
    pub bot_url: Option<String>,
    pub layouts_url: String,
    pub obs: Arc<ObsLink>,
    /// Name of the Streamer.bot password in Windows Credential Manager.
    pub credential: String,
    /// Discord, when it isn't the real one (development and tests).
    pub discord_url: Option<String>,
    /// Where Speaker.bot is, to bring its settings over.
    pub speakerbot: Finder,
}

pub struct App {
    pub url: String,
    pub hub: Arc<hub::Hub>,
}

#[derive(Debug)]
pub enum StartError {
    PortBusy(u16),
    Other(String),
}

/// Only profile names. Layouts state also holds OBS settings and window titles.
pub fn layouts_view(state: &Value) -> Option<Value> {
    let profiles: Vec<Value> = state["profiles"].as_array()?.iter()
        .filter_map(|p| Some(json!({ "id": p["id"].as_str()?, "name": p["name"].as_str()? }))).collect();
    let id = |v: &Value| v.as_str().map_or(Value::Null, |s| json!(s));
    Some(json!({
        "online": true, "profiles": profiles, "active": id(&state["active"]), "wanted": id(&state["wanted"]), "locked": state["lock"].is_string()
    }))
}

async fn follow_layouts(hub: Arc<hub::Hub>, url: String) {
    let client = reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(2)).build().expect("http client");
    let mut known = Value::Null;
    loop {
        let state = match client.get(format!("{url}/api/state")).send().await {
            Ok(r) if r.status().is_success() => r.json::<Value>().await.ok(),
            _ => None,
        };
        match state.as_ref().and_then(layouts_view) {
            Some(view) => { known = view["profiles"].clone(); hub.layouts(view) }
            // Keep the names while Layouts is closed, so saved presets stay readable.
            None => hub.layouts(json!({ "online": false, "profiles": if known.is_null() { json!([]) } else { known.clone() }, "active": null, "wanted": null, "locked": false })),
        }
        tokio::time::sleep(Duration::from_millis(2500)).await;
    }
}

/// Starts everything on the current Tokio runtime.
pub async fn start(opts: Options) -> Result<App, StartError> {
    let other = |e: std::io::Error| StartError::Other(e.to_string());
    // Bind first: a second copy must not touch the settings file.
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", opts.port)).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::AddrInUse || e.raw_os_error() == Some(10013) { StartError::PortBusy(opts.port) } else { other(e) }
    })?;
    let port = listener.local_addr().map_err(other)?.port();
    std::fs::create_dir_all(&opts.data_dir).map_err(other)?;

    let (hub, commands) = hub::Hub::new(store::Store::load(&opts.data_dir), opts.credential, opts.bot_url);
    let _ = hub.obs.set(opts.obs.clone());
    tokio::spawn(bot::run(hub.clone(), commands));
    tokio::spawn(obs::watch(hub.clone(), opts.obs.clone()));
    tokio::spawn(follow_layouts(hub.clone(), opts.layouts_url));
    tokio::spawn(speech::run(hub.clone(), opts.obs.clone(), port));
    tokio::spawn(compat::run(hub.clone()));
    tokio::spawn(hub.clone().faces());
    let announcer = announce::Announcer::new(hub.clone(), opts.obs.clone(), opts.discord_url);
    tokio::spawn(announcer.clone().run());
    media::follow(&hub);
    let ticking = hub.clone();
    tokio::spawn(async move {
        let mut votes = 0;
        let mut every = tokio::time::interval(Duration::from_millis(250));
        loop {
            every.tick().await;
            ticking.tick(&mut votes);
        }
    });
    let app = server::App { hub: hub.clone(), port, public_dir: opts.public_dir, obs: opts.obs, obs_turn: Default::default(), announcer, speakerbot: opts.speakerbot };
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, server::router(app)).await {
            log::line(format!("server stopped: {e}"));
        }
    });
    Ok(App { url: format!("http://127.0.0.1:{port}"), hub })
}

#[test]
fn layouts_view_keeps_names_and_nothing_private() {
    let state = json!({"obsInfo":{"host":"private"},"active":"a","wanted":"b","lock":null,
        "profiles":[{"id":"a","name":"Game","path":"private"},{"id":"b","name":"Chat"},{}]});
    assert_eq!(layouts_view(&state), Some(json!({
        "online":true,"active":"a","wanted":"b","locked":false,"profiles":[{"id":"a","name":"Game"},{"id":"b","name":"Chat"}]
    })));
    assert_eq!(layouts_view(&Value::Null), None);
}
