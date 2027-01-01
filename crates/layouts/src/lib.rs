//! Layouts: game detection, the controller that keeps OBS
//! on the right layout, and the local web server for the control page. The suite starts it with `start`.

pub mod controller;
pub mod games;
pub mod layout;
mod placement;
pub mod server;
pub mod store;

#[cfg(test)]
pub(crate) use kosmik_core::fake_obs;
pub(crate) use kosmik_core::{connection, js, log, obs};
pub use kosmik_core::{hotkeys, link::ObsLink};

use include_dir::{Dir, include_dir};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// The control page, built into the program.
pub static PUBLIC: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/public");

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_PORT: u16 = 7430;
/// The hotkey action that shows one layout: "layout:<id>".
pub const LAYOUT_HOTKEY: &str = "layout:";

/// (action id, layout name) for every layout.
pub fn layout_hotkeys(profiles: &[serde_json::Value]) -> Vec<(String, String)> {
    profiles.iter().filter_map(|p| Some((format!("{LAYOUT_HOTKEY}{}", p["id"].as_str()?), p["name"].as_str().unwrap_or("").to_string()))).collect()
}

/// What the global hotkeys can do, with their out-of-the-box keys (changeable on the page).
pub static HOTKEYS: [hotkeys::Action; 2] = [
    hotkeys::Action { id: "lock", default: "Ctrl+Alt+Shift+L" },
    hotkeys::Action { id: "next", default: "Ctrl+Alt+Shift+N" },
];
const OBS_PROGRAMS: [&str; 3] = ["obs64.exe", "obs32.exe", "obs.exe"];

pub struct Options {
    pub port: u16,
    pub data_dir: PathBuf,
    /// Serve the page from this folder instead of the built-in copy (development).
    pub public_dir: Option<PathBuf>,
    pub obs: Arc<ObsLink>,
    pub hotkeys: hotkeys::Scope,
}

pub struct App {
    pub url: String,
    pub data_dir: PathBuf,
    pub controller: Arc<controller::Controller>,
    pub server: Arc<server::ServerHandle>,
}

#[derive(Debug)]
pub enum StartError {
    PortBusy(u16),
    Other(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::PortBusy(p) => write!(f, "port {p} is busy"),
            StartError::Other(m) => f.write_str(m),
        }
    }
}

/// Starts everything on the current Tokio runtime.
pub async fn start(opts: Options) -> Result<App, StartError> {
    let other = |e: std::io::Error| StartError::Other(e.to_string());
    std::fs::create_dir_all(&opts.data_dir).map_err(other)?;

    // Bind first: if another program has the port, stop before touching OBS.
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", opts.port)).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::AddrInUse || e.raw_os_error() == Some(10013) { StartError::PortBusy(opts.port) } else { other(e) }
    })?;

    let store = Arc::new(store::Store::load(&opts.data_dir).map_err(other)?);
    let hotkeys = opts.hotkeys;
    // One "show this layout" hotkey per layout, following the list as it changes.
    let (s, hk) = (store.clone(), hotkeys.clone());
    let mut revisions = store.revisions();
    tokio::spawn(async move {
        loop {
            hk.set_extra(layout_hotkeys(&s.profiles()));
            if revisions.changed().await.is_err() {
                return;
            }
        }
    });

    let ObsLink { client: obs, connection } = &*opts.obs;
    let s = store.clone();
    let watcher = games::GameWatcher::new(Arc::new(move || s.profiles()), Arc::new(games::list_processes), Some(Arc::new(games::list_windowed)), Duration::from_secs(1));
    // OBS is running but not connected (just opened, or its WebSocket server is still starting): try
    // now rather than at the next retry, so the layout is up as soon as OBS can take it.
    let o = obs.clone();
    watcher.on_poll(move |running| {
        if OBS_PROGRAMS.iter().any(|p| running.contains(*p)) {
            o.nudge();
        }
    });
    let controller = controller::Controller::new(obs.clone(), store, Some(&watcher));
    controller.set_connection(connection.clone());

    let public = match opts.public_dir {
        Some(dir) => server::PublicFiles::Disk(dir),
        None => server::PublicFiles::Embedded(&PUBLIC),
    };
    let server = Arc::new(
        server::start_server(
            listener,
            server::ServerOptions {
                controller: controller.clone(),
                connection: Some(connection.clone()),
                list_apps: Arc::new(games::list_windowed_apps),
                public,
                hotkeys: hotkeys.clone(),
            },
        )
        .await
        .map_err(other)?,
    );

    watcher.start();
        Ok(App { url: server.url.clone(), data_dir: opts.data_dir, controller, server })
}
