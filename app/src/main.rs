// The desktop program: the window, the tray icon, the hotkeys and the updates around kosmik_suite.
//   --autostart  started with Windows: don't open the window
//   --headless   no window or tray, just the servers (development and checks)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod keys;
mod text;
mod tray;
mod updates;
mod window;

use kosmik_core::log;
use kosmik_suite::{Desktop, Options, StartError, Suite};
use std::sync::Arc;
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;
use text::say;

fn message(body: &str, question: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_YESNO, MessageBoxW};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (body, title) = (wide(body), wide("Kosmik Suite"));
    let kind = if question { MB_YESNO } else { MB_OK };
    unsafe { MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), kind | MB_ICONWARNING | MB_SETFOREGROUND) == IDYES }
}

fn start_error(e: &StartError) -> String {
    match e {
        StartError::PortBusy(p) => say(
            "Kosmik Suite couldn't start: port {port} is in use.\n\nIs it already running? Check the system tray.",
            "Kosmik Suite no pudo arrancar: el puerto {port} está en uso.\n\n¿Ya está abierto? Fijate en la bandeja del sistema.",
        ).replace("{port}", &p.to_string()),
        StartError::Other(m) => format!("{}\n\n{m}", say("Kosmik Suite couldn't start:", "Kosmik Suite no pudo arrancar:")),
    }
}

/// Windows' startup list and the updater, for the window's settings.
struct Machine {
    app: AppHandle,
    updates: Arc<updates::Updates>,
    /// False while developing: the startup list stays as it is.
    live: bool,
}

impl Desktop for Machine {
    fn autostart(&self) -> bool {
        self.live && self.app.autolaunch().is_enabled().unwrap_or(false)
    }
    fn set_autostart(&self, on: bool) -> bool {
        if self.live {
            let l = self.app.autolaunch();
            if let Err(e) = if on { l.enable() } else { l.disable() } {
                log::line(format!("start with Windows: {e}"));
            }
        }
        self.autostart()
    }
    fn check_update(&self) {
        self.updates.check_now();
    }
    fn install_update(&self) {
        self.updates.install();
    }
}

/// Stops the parts first, so windows that Programs hid come back. Asks when a page has unsaved changes.
fn quit(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let suite = app.state::<Arc<Suite>>().inner().clone();
        let ask = |section: &'static str, question: &str| {
            let stay = suite.dirty().iter().any(|p| p == section) && !message(question, true);
            if stay {
                window::open(&app, Some(section));
            }
            stay
        };
        if ask("voice", say("Voice has changes you haven't saved. Quit anyway?", "En Voice hay cambios sin guardar. ¿Salir igual?"))
            || ask("stagehand", say("Programs has changes you haven't saved. Quit anyway?", "En Programas hay cambios sin guardar. ¿Salir igual?")) {
            return;
        }
        tauri::async_runtime::block_on(suite.stop());
        app.exit(0);
    });
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("suite").enable_all().build().expect("tokio runtime")
}

fn headless() {
    runtime().block_on(async {
        match Suite::start(Options::from_env()).await {
            Ok(suite) => {
                log::line(format!("Window: {}/", suite.url));
                let _ = tokio::signal::ctrl_c().await;
                suite.stop().await;
            }
            Err(e) => {
                eprintln!("{}", start_error(&e));
                std::process::exit(1);
            }
        }
    });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Programs starts this same file again to open something as administrator.
    if args.get(1).is_some_and(|a| a == kosmik_stagehand::elevated::HELPER_ARG) {
        if let Err(e) = kosmik_stagehand::elevated::run_helper(&args[2..]) {
            eprintln!("Elevated launch helper: {e}");
            std::process::exit(1);
        }
        return;
    }
    let has = |flag: &str| args.iter().any(|a| a == flag);
    // Before the check below: build machines run as administrator, with nobody to read its message.
    if has("--headless") {
        std::panic::set_hook(Box::new(|p| log::line(format!("[crash] {p}"))));
        return headless();
    }
    match kosmik_stagehand::procs::restart_unelevated() {
        Ok(true) => return,
        Ok(false) => {}
        Err(e) => {
            let why = say(
                "Kosmik Suite couldn't start with the Windows desktop's permissions. Open it from the Start menu.",
                "No se pudo abrir Kosmik Suite con los permisos del escritorio de Windows. Abrilo desde el menú Inicio.",
            );
            message(&format!("{why}\n\n{e}"), false);
            std::process::exit(1);
        }
    }
    std::panic::set_hook(Box::new(|p| log::line(format!("[crash] {p}"))));
    let quiet = has("--autostart");
    let opts = Options::from_env();
    let live = opts.old.live;

    let rt = runtime();
    tauri::async_runtime::set(rt.handle().clone());
    let mut builder = tauri::Builder::default();
    if live {
        // A second launch (Start menu, desktop shortcut) opens the window of the running copy and exits
        // here, before touching the ports.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| window::open(app, None)));
    }
    let app = builder
        // The entry is named after productName; the uninstall hook (windows/hooks.nsh) removes it.
        .plugin(tauri_plugin_autostart::Builder::new().arg("--autostart").build())
        // Its own script would swallow the clicks on links: it asks for a permission that this page, served
        // by the suite, doesn't have. Without it they reach window.rs, which opens them in the browser.
        .plugin(tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let suite = match tauri::async_runtime::block_on(Suite::start(opts)) {
                Ok(s) => s,
                Err(e) => {
                    message(&start_error(&e), false);
                    std::process::exit(1);
                }
            };
            text::follow(&suite);
            app.manage(suite.clone());
            app.manage(window::Hidden::default());
            let handle = app.handle().clone();
            let _ = suite.on_ask.set(Box::new(move || {
                let body = say("OBS closed: close the programs too? Open the window to choose.", "OBS se cerró: ¿cerrar también los programas? Abrí la ventana para elegir.");
                if let Err(e) = handle.notification().builder().title("Kosmik Suite").body(body).show() {
                    log::line(format!("the close question could not be shown: {e}"));
                }
            }));
            let updates = updates::Updates::new(app.handle().clone(), suite.clone());
            let machine = Machine { app: app.handle().clone(), updates: updates.clone(), live };
            // Already on: write it again, so it follows the program if it was installed somewhere else.
            if machine.autostart() {
                machine.set_autostart(true);
            }
            suite.set_desktop(Box::new(machine));
            if live {
                updates.watch();
            }
            keys::watch(app.handle(), &suite)?;
            tray::build(app.handle(), &suite)?;
            // Restarted by an update: whoever pressed the button is waiting for the window.
            let updated = std::fs::remove_file(suite.dir.join(updates::UPDATED_FLAG)).is_ok();
            if !quiet || updated || suite.settings()["ready"] != true {
                window::open(app.handle(), None);
            }
            Ok(())
        })
        .on_window_event(|w, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                window::hide(w.app_handle());
            }
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|_app, event| {
            // Closing the window leaves the tray icon: only Quit (an exit with a code) ends the program.
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        }),
        Err(e) => {
            log::line(format!("the program failed: {e}"));
            message(&start_error(&StartError::Other(e.to_string())), false);
            std::process::exit(1);
        }
    }
}
