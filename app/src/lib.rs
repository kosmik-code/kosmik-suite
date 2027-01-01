//! Kosmik Suite: the four parts (Stream, Layouts, Voice, Programs) in one program, with one window,
//! one connection to OBS, one hotkeys file and one settings folder.

pub mod moving;
pub mod parts;
pub mod server;

use kosmik_core::files::{read_json, write_json_atomic};
use kosmik_core::hotkeys::Hotkeys;
use kosmik_core::link::{ObsLink, local_settings};
use kosmik_core::log;
use moving::Old;
use parts::{PARTS, Parts, Ports};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where the window's own page is.
pub const DEFAULT_PORT: u16 = 7428;

pub struct Options {
    pub port: u16,
    pub ports: Ports,
    pub data_dir: PathBuf,
    /// Serve the window's page from this folder instead of the built-in copy (development).
    pub public_dir: Option<PathBuf>,
    pub obs_url: Option<String>,
    pub obs_password: Option<String>,
    pub read_obs: kosmik_core::connection::ReadSettings,
    /// Where the four old programs are.
    pub old: Old,
    /// Name of the Streamer.bot password in Windows Credential Manager.
    pub credential: String,
    /// Where Discord listens.
    pub pipe_paths: Vec<String>,
    /// Streamer.bot, when it isn't the one in the settings (development and checks).
    pub bot_url: Option<String>,
    pub discord_url: Option<String>,
}

impl Options {
    /// KOSMIK_DATA_DIR and KOSMIK_PORT move everything elsewhere (development and checks). With a
    /// data folder of its own, the old programs and Windows' startup list are left alone.
    pub fn from_env() -> Options {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| ".".into());
        let own = env("KOSMIK_DATA_DIR").map(PathBuf::from);
        let base = env("KOSMIK_PORT").and_then(|p| p.parse::<u16>().ok());
        let credential = own.as_ref().map_or("Kosmik Control: Streamer.bot".into(), |d| format!("Kosmik Suite test: {}", d.display()));
        Options {
            port: base.unwrap_or(DEFAULT_PORT),
            ports: base.map_or_else(Ports::default, Ports::from_base),
            public_dir: env("KOSMIK_PUBLIC_DIR").map(PathBuf::from),
            obs_url: env("KOSMIK_OBS_URL"),
            obs_password: std::env::var("KOSMIK_OBS_PASSWORD").ok(),
            read_obs: local_settings(),
            old: Old { folder: env("KOSMIK_OLD_DIR").map_or(appdata.clone(), PathBuf::from), live: own.is_none() },
            data_dir: own.unwrap_or_else(|| appdata.join("Kosmik Suite")),
            credential,
            pipe_paths: env("KOSMIK_DISCORD_PIPE").map_or_else(kosmik_voice::ipc::default_pipe_paths, |p| vec![p]),
            bot_url: env("KOSMIK_BOT_URL"),
            discord_url: env("KOSMIK_DISCORD_URL"),
        }
    }
}

/// What only the desktop program can do (there is none with --headless).
pub trait Desktop: Send + Sync {
    fn autostart(&self) -> bool;
    fn set_autostart(&self, on: bool) -> bool;
    fn check_update(&self);
    fn install_update(&self);
}

pub struct Suite {
    pub dir: PathBuf,
    pub url: String,
    pub link: Arc<ObsLink>,
    pub hotkeys: Arc<Hotkeys>,
    pub parts: Parts,
    pub old: Old,
    pub on_ask: Arc<OnceLock<Box<dyn Fn() + Send + Sync>>>,
    settings: Mutex<Value>,
    desktop: OnceLock<Box<dyn Desktop>>,
    /// What the window shows about updates: null, or { state, version, url, error }.
    update: Mutex<Value>,
    /// The parts whose pages have changes that aren't saved, as the window reports them.
    dirty: Mutex<Vec<String>>,
    /// One move at a time.
    moving: tokio::sync::Mutex<()>,
}

#[derive(Debug)]
pub enum StartError {
    PortBusy(u16),
    Other(String),
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// suite.json: which parts are on, the look and the language, and whether the first choice was made.
fn load_settings(dir: &Path) -> Value {
    let saved = read_json(&dir.join("suite.json"));
    let choice = |k: &str, known: &[&str]| saved[k].as_str().filter(|v| known.contains(v)).map_or(Value::Null, |v| json!(v));
    let parts: Map<String, Value> = PARTS.iter().map(|p| (p.to_string(), json!(saved["parts"][*p] != false))).collect();
    json!({
        "ready": saved["ready"] == true,
        "look": choice("look", &["studio", "daylight", "pixel"]),
        "lang": choice("lang", &["es", "en"]),
        "parts": parts,
        "window": saved["window"],
    })
}

impl Suite {
    /// Starts everything on the current Tokio runtime. The parts wait until the first choice was made.
    pub async fn start(opts: Options) -> Result<Arc<Suite>, StartError> {
        let other = |e: std::io::Error| StartError::Other(e.to_string());
        // Bind first: a second copy must not touch the settings.
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", opts.port)).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::AddrInUse || e.raw_os_error() == Some(10013) { StartError::PortBusy(opts.port) } else { other(e) }
        })?;
        let port = listener.local_addr().map_err(other)?.port();
        let url = format!("http://127.0.0.1:{port}");
        std::fs::create_dir_all(&opts.data_dir).map_err(other)?;
        log::to_file(&opts.data_dir.join("kosmik-suite.log"));
        log::line(format!("Kosmik Suite {VERSION}"));
        kosmik_core::ui::set_window_origin(&url);

        let link = ObsLink::start(&opts.data_dir, opts.obs_url, opts.obs_password, opts.read_obs);
        let mut status = link.client.status_watch();
        tokio::spawn(async move {
            let mut last = String::new();
            while status.changed().await.is_ok() {
                let s = status.borrow_and_update().clone();
                let text = if s.message.is_empty() { s.state } else { format!("{}: {}", s.state, s.message) };
                // Retries while OBS is closed repeat the same status: log it once.
                if text != last && text != "connecting" {
                    log::line(format!("[obs] {text}"));
                    last = text;
                }
            }
        });
        let hotkeys = Hotkeys::load(&opts.data_dir, &[
            ("control", &kosmik_control::HOTKEYS),
            ("layouts", &kosmik_layouts::HOTKEYS),
            ("voice", &kosmik_voice::HOTKEYS),
            ("stagehand", &kosmik_stagehand::HOTKEYS),
        ]);
        let on_ask = Arc::new(OnceLock::new());
        let parts = Parts::new(parts::Setup {
            dir: opts.data_dir.clone(),
            ports: opts.ports,
            link: link.clone(),
            hotkeys: hotkeys.clone(),
            credential: opts.credential,
            pipe_paths: opts.pipe_paths,
            bot_url: opts.bot_url,
            discord_url: opts.discord_url,
            on_ask: on_ask.clone(),
        });
        let settings = load_settings(&opts.data_dir);
        let suite = Arc::new(Suite {
            dir: opts.data_dir,
            url,
            link,
            hotkeys,
            parts,
            old: opts.old,
            on_ask,
            settings: Mutex::new(settings),
            desktop: OnceLock::new(),
            update: Mutex::new(Value::Null),
            dirty: Mutex::new(vec![]),
            moving: tokio::sync::Mutex::new(()),
        });
        let app = server::App { suite: suite.clone(), port, public_dir: opts.public_dir };
        tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, server::router(app)).await {
                log::line(format!("server stopped: {e}"));
            }
        });
        suite.start_parts();
        Ok(suite)
    }

    /// Starts the parts that are on, once the first choice was made.
    pub fn start_parts(&self) {
        let settings = self.settings();
        if settings["ready"] == true {
            for part in PARTS {
                self.parts.set(part, settings["parts"][part] == true);
            }
        }
    }

    pub fn settings(&self) -> Value {
        lock(&self.settings).clone()
    }

    fn save(&self, change: impl FnOnce(&mut Value)) -> std::io::Result<()> {
        let mut s = lock(&self.settings);
        let mut next = s.clone();
        change(&mut next);
        write_json_atomic(&self.dir.join("suite.json"), &next)?;
        *s = next;
        Ok(())
    }

    /// { look, lang, parts: { id: bool } }, each optional.
    pub fn change(&self, body: &Value) -> Result<(), &'static str> {
        let one_of = |k: &str, known: &[&str]| body[k].is_null() || body[k].as_str().is_some_and(|v| known.contains(&v));
        let parts = body["parts"].as_object().cloned().unwrap_or_default();
        if !one_of("look", &["studio", "daylight", "pixel"]) || !one_of("lang", &["es", "en"]) || parts.iter().any(|(k, v)| !PARTS.contains(&k.as_str()) || !v.is_boolean()) {
            return Err("invalid");
        }
        self.save(|s| {
            for k in ["look", "lang"] {
                if !body[k].is_null() {
                    s[k] = body[k].clone();
                }
            }
            for (k, v) in &parts {
                s["parts"][k] = v.clone();
            }
        }).map_err(|_| "not_saved")?;
        if self.settings()["ready"] == true {
            for part in PARTS {
                if let Some(on) = parts.get(part) {
                    self.parts.set(part, on == true);
                }
            }
        }
        Ok(())
    }

    /// The first choice: `import` brings the old programs' settings in, else every part starts empty.
    /// Also later, from Settings, to bring them in again. `sure`: OBS can't be asked, and the user
    /// said nothing is live.
    pub async fn move_in(&self, import: bool, autostart: bool, sure: bool) -> Result<(), &'static str> {
        let Ok(_turn) = self.moving.try_lock() else { return Err("moving") };
        if import && !sure {
            match self.live().await {
                Some(true) => return Err("live"),
                None => return Err("live_unknown"),
                Some(false) => {}
            }
        }
        if import {
            self.parts.stop_all().await;
            let (dir, old, link, hotkeys) = (self.dir.clone(), self.old.clone(), self.link.clone(), self.hotkeys.clone());
            let done = tokio::task::spawn_blocking(move || moving::bring_in(&old, &dir)).await.unwrap_or(Err("move_failed"));
            match done {
                Ok(obs) => {
                    hotkeys.reload();
                    if let Some(saved) = obs {
                        if link.connection.save(&saved, std::time::Duration::ZERO).await.is_err() {
                            log::line("the old OBS connection could not be used: it stays automatic");
                        }
                    }
                }
                Err(e) => {
                    self.start_parts();
                    return Err(e);
                }
            }
        }
        self.save(|s| s["ready"] = json!(true)).map_err(|_| "not_saved")?;
        if let Some(d) = self.desktop.get() {
            d.set_autostart(autostart);
        }
        self.start_parts();
        Ok(())
    }

    /// Streaming or recording right now. Some(false) without asking when OBS isn't even open.
    pub async fn live(&self) -> Option<bool> {
        if self.link.ready().await.is_ok() {
            if let Some(busy) = self.link.busy().await {
                return Some(busy);
            }
        }
        let open = tokio::task::spawn_blocking(moving::obs_open).await.unwrap_or(true);
        if open { None } else { Some(false) }
    }

    pub fn set_desktop(&self, d: Box<dyn Desktop>) {
        let _ = self.desktop.set(d);
    }

    pub fn desktop(&self) -> Option<&dyn Desktop> {
        self.desktop.get().map(|d| &**d)
    }

    pub fn update(&self) -> Value {
        lock(&self.update).clone()
    }

    pub fn set_update(&self, v: Value) {
        *lock(&self.update) = v;
    }

    /// The parts whose pages have edits that aren't saved.
    pub fn dirty(&self) -> Vec<String> {
        lock(&self.dirty).clone()
    }

    pub fn set_dirty(&self, parts: Vec<String>) {
        *lock(&self.dirty) = parts;
    }

    /// Everything the window shows. Never a password or a token.
    pub fn state(&self) -> Value {
        let (settings, h) = (self.settings(), self.parts.handles());
        let status = self.link.client.status();
        json!({
            "version": VERSION,
            "ready": settings["ready"],
            "look": settings["look"],
            "lang": settings["lang"],
            "parts": self.parts.view(&settings["parts"]),
            "obs": { "state": status.state, "why": self.link.problem().map(|p| p.code) },
            "obsInfo": self.link.connection.view(),
            "discord": h.voice.map(|v| v.discord.status().state),
            "bot": h.control.map(|c| c.hub.status()),
            "hotkeys": self.hotkeys.view(),
            "autostart": self.desktop.get().map(|d| d.autostart()),
            "update": self.update(),
            "old": moving::list(&self.old),
        })
    }

    /// Where the window was, for the next time it opens.
    pub fn remember_window(&self, place: Value) {
        let _ = self.save(|s| s["window"] = place);
    }

    /// Windows that Programs hid come back, and every part stops.
    pub async fn stop(&self) {
        self.parts.stop_all().await;
    }
}

#[cfg(test)]
mod tests;
