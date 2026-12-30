//! Programs (Stagehand): watches for OBS, starts the stream software in order, and serves the
//! control page. The suite starts it with `start`.

pub mod browse;
pub mod config;
pub mod elevated;
pub mod engine;
pub mod preflight;
pub mod presets;
pub mod procs;
pub mod server;

pub(crate) use kosmik_core::log;
pub use kosmik_core::{hotkeys, link::ObsLink};

use include_dir::{Dir, include_dir};
use std::path::PathBuf;
use std::sync::Arc;

/// The control page, built into the program.
pub static PUBLIC: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/public");

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_PORT: u16 = 7431;
/// What the global hotkeys can do, with their out-of-the-box keys (changeable on the page; "" = off).
pub static HOTKEYS: [hotkeys::Action; 3] = [
    hotkeys::Action { id: "start_everything", default: "Ctrl+Alt+Shift+S" },
    hotkeys::Action { id: "stop_all", default: "" },
    hotkeys::Action { id: "next_profile", default: "" },
];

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
    pub server: Arc<server::ServerHandle>,
    pub config: Arc<config::Config>,
    pub engine: Arc<engine::Engine>,
}

#[derive(Debug)]
pub enum StartError {
    PortBusy(u16),
    Other(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::PortBusy(p) => write!(f, "port {p} is in use"),
            StartError::Other(m) => f.write_str(m),
        }
    }
}

/// Starts everything on the current Tokio runtime.
pub async fn start(opts: Options) -> Result<App, StartError> {
    let other = |e: std::io::Error| StartError::Other(e.to_string());
    std::fs::create_dir_all(&opts.data_dir).map_err(other)?;

    // Bind first: if another program has the port, stop before starting anything.
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", opts.port)).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::AddrInUse || e.raw_os_error() == Some(10013) { StartError::PortBusy(opts.port) } else { other(e) }
    })?;
    let config = config::Config::load(&opts.data_dir);
    let engine = engine::Engine::new(Arc::new(procs::WinOs::default()), config.clone(), std::time::Duration::from_secs(1));
    engine.watch();
    let public = match opts.public_dir {
        Some(dir) => server::PublicFiles::Disk(dir),
        None => server::PublicFiles::Embedded(&PUBLIC),
    };
    let server = Arc::new(server::start_server(listener, server::ServerOptions { public, hotkeys: opts.hotkeys, config: config.clone(), engine: engine.clone(), obs: Some(opts.obs) }).await.map_err(other)?);
    Ok(App { url: server.url.clone(), data_dir: opts.data_dir, server, config, engine })
}
