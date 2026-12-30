//! Updates for the installed app. Tauri's updater reads latest.json from the newest GitHub release
//! and only accepts an installer signed with the key whose public half is in tauri.conf.json.
//! Installing only happens when the user asks, never while OBS streams or records (server.rs), and
//! settings in the data folder are untouched.
//!   KOSMIK_UPDATE_URL  use this latest.json instead (testing)

use kosmik_core::log;
use kosmik_suite::Suite;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_updater::{Update, Updater, UpdaterExt};

const REPO: &str = "kosmik-code/kosmik-suite";
const FIRST_CHECK: Duration = Duration::from_secs(10);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Written just before installing, so the restarted app opens its window again.
pub const UPDATED_FLAG: &str = "updated.flag";

pub struct Updates {
    app: AppHandle,
    suite: Arc<Suite>,
    pending: Mutex<Option<Update>>,
    installing: AtomicBool,
}

impl Updates {
    pub fn new(app: AppHandle, suite: Arc<Suite>) -> Arc<Self> {
        Arc::new(Updates { app, suite, pending: Mutex::new(None), installing: AtomicBool::new(false) })
    }

    /// Checks shortly after start, then every few hours: the app runs for days at a time.
    pub fn watch(self: &Arc<Self>) {
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(FIRST_CHECK).await;
            loop {
                me.check().await;
                tokio::time::sleep(EVERY).await;
            }
        });
    }

    pub fn check_now(self: &Arc<Self>) {
        let me = self.clone();
        tauri::async_runtime::spawn(async move { me.check().await });
    }

    fn updater(&self) -> Result<Updater, String> {
        let mut b = self.app.updater_builder();
        if let Some(url) = std::env::var("KOSMIK_UPDATE_URL").ok().filter(|u| !u.is_empty()) {
            b = b.endpoints(vec![url.parse::<tauri::Url>().map_err(|e| e.to_string())?]).map_err(|e| e.to_string())?;
        }
        b.build().map_err(|e| e.to_string())
    }

    fn pending(&self) -> Option<Update> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    async fn check(&self) {
        if self.installing.load(Ordering::SeqCst) {
            return;
        }
        let known = self.pending().is_some();
        if !known {
            self.suite.set_update(json!({ "state": "checking" }));
        }
        let found = match self.updater() {
            Ok(u) => u.check().await.map_err(|e| e.to_string()),
            Err(e) => Err(e),
        };
        match found {
            Ok(Some(update)) => self.offer(update, false),
            Ok(None) if !known => self.suite.set_update(json!({ "state": "current" })),
            Ok(None) => {}
            Err(e) => {
                log::line(format!("[update] check failed: {e}"));
                if !known {
                    self.suite.set_update(json!({ "state": "unknown" }));
                }
            }
        }
    }

    fn offer(&self, update: Update, failed: bool) {
        let version = update.version.clone();
        if self.pending().is_none_or(|p| p.version != version) {
            log::line(format!("[update] version {version} is available"));
        }
        *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(update);
        self.suite.set_update(json!({
            "state": "available", "version": version, "failed": failed,
            "url": format!("https://github.com/{REPO}/releases/tag/v{version}"),
        }));
    }

    /// Downloads, checks the signature and runs the installer, which closes this copy and starts the new one.
    pub fn install(self: &Arc<Self>) {
        let Some(update) = self.pending() else { return };
        if self.installing.swap(true, Ordering::SeqCst) {
            return;
        }
        log::line(format!("[update] installing version {}", update.version));
        self.suite.set_update(json!({ "state": "installing", "version": update.version }));
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let flag = me.suite.dir.join(UPDATED_FLAG);
            // On success this doesn't return: the installer takes over and the process exits, so the
            // parts stop first.
            let result = match update.download(|_, _| {}, || {}).await {
                // A stream may have started while it downloaded: it is offered again later.
                Ok(_) if me.suite.live().await == Some(true) => {
                    log::line("[update] not installed: OBS is streaming or recording now");
                    me.installing.store(false, Ordering::SeqCst);
                    me.offer(update, false);
                    return;
                }
                Ok(bytes) => {
                    let _ = std::fs::write(&flag, "");
                    me.suite.stop().await;
                    update.install(bytes)
                }
                Err(e) => Err(e),
            };
            let _ = std::fs::remove_file(&flag);
            let e = result.err().map(|e| e.to_string()).unwrap_or_else(|| "the installer did not start".into());
            log::line(format!("[update] install failed: {e}"));
            me.suite.start_parts();
            me.installing.store(false, Ordering::SeqCst);
            me.offer(update, true);
        });
    }
}
