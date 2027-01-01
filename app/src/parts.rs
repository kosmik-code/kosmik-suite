//! The four parts, each on its own Tokio runtime: one can stop, fail and start again without the
//! others noticing. One thread starts, stops and looks after them.

use kosmik_core::hotkeys::Hotkeys;
use kosmik_core::link::ObsLink;
use kosmik_core::log;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;

/// In the order of the window. Also the names of their settings folders and hotkeys.
pub const PARTS: [&str; 4] = ["control", "layouts", "voice", "stagehand"];

const LOOK_EVERY: Duration = Duration::from_millis(if cfg!(test) { 250 } else { 5000 });
/// Looks in a row without an answer before a part is started again.
const MISSES: u32 = 3;
const FIRST_RETRY: Duration = Duration::from_millis(if cfg!(test) { 250 } else { 5000 });
const LAST_RETRY: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
pub struct Ports {
    pub voice: u16,
    pub layouts: u16,
    pub stagehand: u16,
    pub control: u16,
}

impl Default for Ports {
    /// The addresses the old programs had: OBS sources, docks and Stream Deck keys keep working.
    fn default() -> Self {
        Ports { voice: kosmik_voice::DEFAULT_PORT, layouts: kosmik_layouts::DEFAULT_PORT, stagehand: kosmik_stagehand::DEFAULT_PORT, control: kosmik_control::DEFAULT_PORT }
    }
}

impl Ports {
    /// The ones right after `base`; all free ones for 0.
    pub fn from_base(base: u16) -> Ports {
        let at = |n: u16| if base == 0 { 0 } else { base + n };
        Ports { voice: at(1), layouts: at(2), stagehand: at(3), control: at(4) }
    }

    fn of(&self, part: &str) -> u16 {
        match part {
            "voice" => self.voice,
            "layouts" => self.layouts,
            "stagehand" => self.stagehand,
            _ => self.control,
        }
    }
}

pub struct Setup {
    pub dir: PathBuf,
    pub ports: Ports,
    pub link: Arc<ObsLink>,
    pub hotkeys: Arc<Hotkeys>,
    pub credential: String,
    /// Where Discord listens.
    pub pipe_paths: Vec<String>,
    /// Streamer.bot, when it isn't the one in the settings.
    pub bot_url: Option<String>,
    /// Discord, when it isn't the real one.
    pub discord_url: Option<String>,
    /// Called when OBS closed and Programs asks whether to close the rest.
    pub on_ask: Arc<OnceLock<Box<dyn Fn() + Send + Sync>>>,
}

/// The parts that are running now, for the tray, the hotkeys and the window's status line.
#[derive(Clone, Default)]
pub struct Handles {
    pub voice: Option<Arc<kosmik_voice::App>>,
    pub layouts: Option<Arc<kosmik_layouts::App>>,
    pub stagehand: Option<Arc<kosmik_stagehand::App>>,
    pub control: Option<Arc<kosmik_control::App>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Off,
    Starting,
    On { url: String },
    /// `code`: "port_busy" (`detail` is the port) or "failed".
    Failed { code: &'static str, detail: String },
}

enum Command {
    Set(&'static str, bool),
    Restart(&'static str),
    StopAll(tokio::sync::oneshot::Sender<()>),
    #[cfg(test)]
    Break(&'static str),
}

struct Shared {
    status: Mutex<HashMap<&'static str, Status>>,
    handles: Mutex<Handles>,
}

pub struct Parts {
    tx: Mutex<Sender<Command>>,
    shared: Arc<Shared>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn known(part: &str) -> Option<&'static str> {
    PARTS.into_iter().find(|p| *p == part)
}

impl Parts {
    pub fn new(setup: Setup) -> Parts {
        for part in PARTS {
            setup.hotkeys.enable(part, false);
        }
        let shared = Arc::new(Shared { status: Mutex::new(PARTS.iter().map(|p| (*p, Status::Off)).collect()), handles: Mutex::default() });
        let (tx, rx) = channel();
        let keeper = Keeper { setup, shared: shared.clone(), wanted: HashMap::new() };
        std::thread::Builder::new().name("parts".into()).spawn(move || keeper.run(rx)).expect("parts thread");
        Parts { tx: Mutex::new(tx), shared }
    }

    fn send(&self, c: Command) {
        let _ = lock(&self.tx).send(c);
    }

    pub fn set(&self, part: &str, on: bool) {
        if let Some(part) = known(part) {
            self.send(Command::Set(part, on));
        }
    }

    pub fn restart(&self, part: &str) {
        if let Some(part) = known(part) {
            self.send(Command::Restart(part));
        }
    }

    /// Returns when every part has stopped.
    pub async fn stop_all(&self) {
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.send(Command::StopAll(tx));
        let _ = rx.await;
    }

    pub fn status(&self, part: &str) -> Status {
        lock(&self.shared.status).get(part).cloned().unwrap_or(Status::Off)
    }

    pub fn handles(&self) -> Handles {
        lock(&self.shared.handles).clone()
    }

    /// [{ id, on, state, url, code, detail }] in the order of the window.
    pub fn view(&self, on: &Value) -> Value {
        Value::Array(PARTS.iter().map(|p| {
            let mut v = json!({ "id": p, "on": on[*p] });
            match self.status(p) {
                Status::Off => v["state"] = json!("off"),
                Status::Starting => v["state"] = json!("starting"),
                Status::On { url } => { v["state"] = json!("on"); v["url"] = json!(url) }
                Status::Failed { code, detail } => { v["state"] = json!("failed"); v["code"] = json!(code); v["detail"] = json!(detail) }
            }
            v
        }).collect())
    }

    #[cfg(test)]
    pub fn break_down(&self, part: &'static str) {
        self.send(Command::Break(part));
    }
}

/// A part that should be running.
struct Wanted {
    runtime: Option<Runtime>,
    port: u16,
    misses: u32,
    /// Not running: when to try again, and how long to wait after that.
    next: Instant,
    wait: Duration,
}

struct Keeper {
    setup: Setup,
    shared: Arc<Shared>,
    wanted: HashMap<&'static str, Wanted>,
}

impl Keeper {
    fn run(mut self, rx: Receiver<Command>) {
        let mut look = Instant::now() + LOOK_EVERY;
        loop {
            match rx.recv_timeout(look.saturating_duration_since(Instant::now())) {
                Ok(Command::Set(part, true)) if !self.wanted.contains_key(part) => {
                    self.wanted.insert(part, Wanted { runtime: None, port: 0, misses: 0, next: Instant::now(), wait: FIRST_RETRY });
                    self.start(part);
                }
                Ok(Command::Set(_, true)) => {}
                Ok(Command::Set(part, false)) => self.stop(part),
                Ok(Command::Restart(part)) => {
                    if self.wanted.contains_key(part) {
                        self.halt(part);
                        self.start(part);
                    }
                }
                Ok(Command::StopAll(done)) => {
                    for part in PARTS {
                        self.stop(part);
                    }
                    let _ = done.send(());
                }
                #[cfg(test)]
                Ok(Command::Break(part)) => {
                    if let Some(rt) = self.wanted.get_mut(part).and_then(|w| w.runtime.replace(runtime(part).unwrap())) {
                        rt.shutdown_timeout(Duration::from_secs(1));
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.look();
                    look = Instant::now() + LOOK_EVERY;
                }
                Err(RecvTimeoutError::Disconnected) => {
                    for part in PARTS {
                        self.stop(part);
                    }
                    return;
                }
            }
        }
    }

    fn show(&self, part: &'static str, s: Status) {
        lock(&self.shared.status).insert(part, s);
    }

    /// Asks every part something small; starts the ones that are down and due.
    fn look(&mut self) {
        for part in PARTS {
            let Some(w) = self.wanted.get_mut(part) else { continue };
            if w.runtime.is_none() {
                if Instant::now() >= w.next {
                    self.start(part);
                }
                continue;
            }
            if answers(w.port, part) {
                w.misses = 0;
                w.wait = FIRST_RETRY;
                continue;
            }
            w.misses += 1;
            if w.misses >= MISSES {
                log::line(format!("[{part}] stopped answering: starting it again"));
                self.halt(part);
                self.start(part);
            }
        }
    }

    fn start(&mut self, part: &'static str) {
        self.show(part, Status::Starting);
        let port = self.setup.ports.of(part);
        // A panic while starting is this part's problem only.
        let started = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let rt = runtime(part).map_err(|e| ("failed", e.to_string()))?;
            match rt.block_on(launch(part, port, &self.setup)) {
                Ok(on) => Ok((rt, on)),
                Err(e) => {
                    rt.shutdown_timeout(Duration::from_secs(1));
                    Err(e)
                }
            }
        }))
        .unwrap_or_else(|_| Err(("failed", "it crashed while starting".into())));
        let Some(w) = self.wanted.get_mut(part) else { return };
        match started {
            Ok((rt, (url, put))) => {
                w.port = url.rsplit(':').next().and_then(|p| p.parse().ok()).unwrap_or(port);
                w.runtime = Some(rt);
                w.misses = 0;
                put(&mut lock(&self.shared.handles));
                self.setup.hotkeys.enable(part, true);
                log::line(format!("[{part}] {url}"));
                self.show(part, Status::On { url });
            }
            Err((code, detail)) => {
                w.next = Instant::now() + w.wait;
                w.wait = (w.wait * 2).min(LAST_RETRY);
                let next = Status::Failed { code, detail: detail.clone() };
                log::line(format!("[{part}] could not start: {code} {detail}"));
                self.show(part, next);
            }
        }
    }

    /// Stops it for now; it stays wanted.
    fn halt(&mut self, part: &'static str) {
        self.setup.hotkeys.enable(part, false);
        let mut h = lock(&self.shared.handles);
        // Windows that Programs hid come back.
        if let (true, Some(s)) = (part == "stagehand", &h.stagehand) {
            s.engine.release_windows();
        }
        match part {
            "voice" => h.voice = None,
            "layouts" => h.layouts = None,
            "stagehand" => h.stagehand = None,
            _ => h.control = None,
        }
        drop(h);
        if let Some(rt) = self.wanted.get_mut(part).and_then(|w| w.runtime.take()) {
            rt.shutdown_timeout(Duration::from_secs(3));
        }
    }

    fn stop(&mut self, part: &'static str) {
        if self.wanted.contains_key(part) {
            self.halt(part);
            self.wanted.remove(part);
            log::line(format!("[{part}] off"));
        }
        self.show(part, Status::Off);
    }
}

fn runtime(part: &str) -> std::io::Result<Runtime> {
    // Two worker threads are plenty for a page that polls and a connection or two.
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name(part).enable_all().build()
}

/// The folder of Speaker.bot, when it is one of the programs of the Programs page.
fn speakerbot(programs: &std::path::Path) -> Option<std::path::PathBuf> {
    let list: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(programs).ok()?).ok()?;
    list["apps"].as_array()?.iter().filter_map(|a| a["path"].as_str()).map(std::path::Path::new)
        .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Speaker.bot.exe"))).and_then(|p| p.parent()).map(Into::into)
}

/// Its address, and how to put it among the running ones.
type On = (String, Box<dyn FnOnce(&mut Handles)>);

async fn launch(part: &str, port: u16, s: &Setup) -> Result<On, (&'static str, String)> {
    let busy = |p: u16| ("port_busy", p.to_string());
    let (data_dir, obs) = (s.dir.join(part), s.link.clone());
    match part {
        "voice" => {
            let opts = kosmik_voice::Options { port, data_dir, public_dir: None, pipe_paths: s.pipe_paths.clone(), obs, hotkeys: s.hotkeys.scope("voice") };
            let app = kosmik_voice::start(opts).await.map_err(|e| match e {
                kosmik_voice::StartError::PortBusy(p) => busy(p),
                kosmik_voice::StartError::Other(m) => ("failed", m),
            })?;
            Ok((app.url.clone(), Box::new(move |h| h.voice = Some(Arc::new(app)))))
        }
        "layouts" => {
            let opts = kosmik_layouts::Options { port, data_dir, public_dir: None, obs, hotkeys: s.hotkeys.scope("layouts") };
            let app = kosmik_layouts::start(opts).await.map_err(|e| match e {
                kosmik_layouts::StartError::PortBusy(p) => busy(p),
                kosmik_layouts::StartError::Other(m) => ("failed", m),
            })?;
            Ok((app.url.clone(), Box::new(move |h| h.layouts = Some(Arc::new(app)))))
        }
        "stagehand" => {
            let opts = kosmik_stagehand::Options { port, data_dir, public_dir: None, obs, hotkeys: s.hotkeys.scope("stagehand") };
            let app = kosmik_stagehand::start(opts).await.map_err(|e| match e {
                kosmik_stagehand::StartError::PortBusy(p) => busy(p),
                kosmik_stagehand::StartError::Other(m) => ("failed", m),
            })?;
            let ask = s.on_ask.clone();
            app.engine.set_notifier(Arc::new(move || {
                if let Some(tell) = ask.get() {
                    tell();
                }
            }));
            Ok((app.url.clone(), Box::new(move |h| h.stagehand = Some(Arc::new(app)))))
        }
        _ => {
            let layouts_url = format!("http://127.0.0.1:{}", s.ports.layouts);
            let programs = s.dir.join("stagehand").join("config.json");
            let speakerbot = Arc::new(move || speakerbot(&programs));
            let opts = kosmik_control::Options { port, data_dir, public_dir: None, bot_url: s.bot_url.clone(), layouts_url, obs, credential: s.credential.clone(), discord_url: s.discord_url.clone(), speakerbot };
            let app = kosmik_control::start(opts).await.map_err(|e| match e {
                kosmik_control::StartError::PortBusy(p) => busy(p),
                kosmik_control::StartError::Other(m) => ("failed", m),
            })?;
            Ok((app.url.clone(), Box::new(move |h| h.control = Some(Arc::new(app)))))
        }
    }
}

/// Whether the part's server answers a small question within two seconds.
fn answers(port: u16, part: &str) -> bool {
    let path = match part {
        "voice" => "/api/discord",
        "control" => "/api/health",
        _ => "/api/state",
    };
    let limit = Duration::from_secs(2);
    let ask = || -> std::io::Result<bool> {
        let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), limit)?;
        s.set_read_timeout(Some(limit))?;
        s.set_write_timeout(Some(limit))?;
        write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")?;
        let mut head = [0u8; 12];
        s.read_exact(&mut head)?;
        let ok = head.starts_with(b"HTTP/1.1 200");
        // Read to the end: closing early would make the server log a broken connection.
        let mut rest = [0u8; 16 * 1024];
        while s.read(&mut rest)? > 0 {}
        Ok(ok)
    };
    ask().unwrap_or(false)
}
