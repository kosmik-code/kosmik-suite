//! The tray icon: opens the window, says how things are, and does the few things worth doing without
//! it. A look every second keeps it right; only what changed is written.

use crate::text::say;
use crate::{quit, window};
use kosmik_core::log;
use kosmik_suite::Suite;
use kosmik_suite::parts::{Handles, Status};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

/// Windows menus treat "&" as a shortcut marker; "&&" shows one.
fn plain(s: &str) -> String {
    s.replace('&', "&&")
}

fn obs(state: &str) -> &'static str {
    match state {
        "connected" => say("OBS: connected", "OBS: conectado"),
        "connecting" => say("OBS: connecting…", "OBS: conectando…"),
        "auth_failed" => say("OBS rejected the password", "OBS rechazó la contraseña"),
        _ => say("OBS isn't connected", "OBS no está conectado"),
    }
}

fn discord(state: &str) -> &'static str {
    match state {
        "ready" => say("Discord: connected", "Discord: conectado"),
        "connecting" => say("Discord: connecting…", "Discord: conectando…"),
        "authorizing" => say("Discord: waiting for your approval", "Discord: esperando tu aprobación"),
        "discord_closed" => say("Discord isn't open", "Discord no está abierto"),
        "setup_required" => say("Discord: set it up in Voice", "Discord: configuralo en Voice"),
        _ => say("Discord needs attention: open Voice", "Discord: revisá Voice"),
    }
}

fn bot(state: &str) -> &'static str {
    match state {
        "online" => say("Streamer.bot: connected", "Streamer.bot: conectado"),
        "auth" => say("Streamer.bot needs its password", "Streamer.bot pide su contraseña"),
        "denied" => say("Streamer.bot rejected the password", "Streamer.bot rechazó la contraseña"),
        _ => say("Streamer.bot isn't open", "Streamer.bot no está abierto"),
    }
}

/// A ticked list: (id, text, ticked).
type Rows = Vec<(String, String, bool)>;

struct Items {
    menu: Menu<Wry>,
    update: MenuItem<Wry>,
    open: MenuItem<Wry>,
    obs: MenuItem<Wry>,
    discord: MenuItem<Wry>,
    bot: MenuItem<Wry>,
    start_all: MenuItem<Wry>,
    skip: CheckMenuItem<Wry>,
    profiles: Submenu<Wry>,
    layouts: Submenu<Wry>,
    hide: CheckMenuItem<Wry>,
    autostart: CheckMenuItem<Wry>,
    quit: MenuItem<Wry>,
}

/// What the menu says now.
#[derive(PartialEq, Clone, Default)]
struct Shown {
    texts: Vec<(String, bool)>,
    ticks: [bool; 3],
    profiles: Rows,
    layouts: Rows,
    update: Option<(String, bool)>,
    tip: String,
}

fn look(suite: &Suite) -> Shown {
    let h: Handles = suite.parts.handles();
    let obs_text = obs(&suite.link.client.status().state);
    let discord_text = h.voice.as_ref().map(|v| discord(&v.discord.status().state));
    let bot_text = h.control.as_ref().map(|c| bot(&c.hub.status()));
    let hidden = h.voice.as_ref().is_some_and(|v| v.server.hidden());
    let key = suite.hotkeys.key("voice.hide");
    let hide = say("Hide the voice overlay", "Ocultar el overlay de voz");
    let mut layouts = Rows::new();
    let mut layout = None;
    if let Some(l) = &h.layouts {
        let locked = l.controller.lock_id();
        layouts.push(("lock:".into(), say("Automatic (follows your games)", "Automático (según el juego)").into(), locked.is_none()));
        for p in l.controller.store.profiles() {
            let Some(id) = p["id"].as_str() else { continue };
            layouts.push((format!("lock:{id}"), plain(p["name"].as_str().unwrap_or("")), locked.as_deref() == Some(id)));
        }
        layout = l.controller.active().and_then(|id| l.controller.profile(&id)).and_then(|p| p["name"].as_str().map(String::from));
    }
    let mut profiles = Rows::new();
    if let Some(p) = &h.stagehand {
        let c = p.config.get();
        profiles = c.profiles.iter().map(|p| (format!("profile:{}", p.id), plain(&p.name), p.id == c.active_profile)).collect();
    }
    let failed = kosmik_suite::parts::PARTS.iter().any(|p| matches!(suite.parts.status(p), Status::Failed { .. }));
    let u = suite.update();
    let update = u["version"].as_str().map(|v| {
        let installing = u["state"] == "installing";
        (if installing { say("Updating…", "Actualizando…").into() } else { say("Install update {v}", "Instalar la actualización {v}").replace("{v}", v) }, !installing)
    });
    let mut tip = vec!["Kosmik Suite".to_string()];
    if failed {
        tip.push(say("something needs attention", "algo necesita atención").into());
    }
    if hidden {
        tip.push(say("voice overlay hidden", "overlay de voz oculto").into());
    }
    tip.push(obs_text.into());
    tip.extend(layout);
    Shown {
        texts: vec![
            (say("Open Kosmik Suite", "Abrir Kosmik Suite").into(), true),
            (obs_text.into(), false),
            (discord_text.unwrap_or(say("Voice is off", "Voice está apagado")).into(), false),
            (bot_text.unwrap_or(say("Stream is off", "Stream está apagado")).into(), false),
            (say("Start OBS and the programs", "Abrir OBS y los programas").into(), h.stagehand.is_some()),
            (say("Don't start the programs next time OBS opens", "No arrancar los programas la próxima vez que se abra OBS").into(), h.stagehand.is_some()),
            (say("Programs profile", "Perfil de programas").into(), profiles.len() > 1),
            (say("Choose layout", "Elegir layout").into(), layouts.len() > 1),
            (if key.is_empty() { hide.into() } else { format!("{hide} ({key})") }, h.voice.is_some()),
            (say("Start with Windows", "Iniciar con Windows").into(), true),
            (say("Quit", "Salir").into(), true),
        ],
        ticks: [h.stagehand.as_ref().is_some_and(|p| p.engine.skip_next()), hidden, suite.desktop().is_some_and(|d| d.autostart())],
        profiles,
        layouts,
        update,
        // Windows cuts longer ones off.
        tip: tip.join(" · ").chars().take(120).collect(),
    }
}

impl Items {
    fn fill(app: &AppHandle, sub: &Submenu<Wry>, rows: &Rows) -> tauri::Result<()> {
        for item in sub.items()? {
            sub.remove(&item)?;
        }
        for (id, text, on) in rows {
            sub.append(&CheckMenuItem::with_id(app, id, text, true, *on, None::<&str>)?)?;
        }
        Ok(())
    }

    fn write(&self, app: &AppHandle, was: &Shown, now: &Shown, clicked: bool) -> tauri::Result<()> {
        type Line<'a> = (&'a dyn Fn(&str) -> tauri::Result<()>, &'a dyn Fn(bool) -> tauri::Result<()>);
        macro_rules! line { ($i:expr) => { (&|t: &str| $i.set_text(t), &|e: bool| $i.set_enabled(e)) } }
        let lines: [Line; 11] = [
            line!(self.open), line!(self.obs), line!(self.discord), line!(self.bot), line!(self.start_all), line!(self.skip),
            line!(self.profiles), line!(self.layouts), line!(self.hide), line!(self.autostart), line!(self.quit),
        ];
        for (i, (text, enabled)) in lines.iter().enumerate() {
            if was.texts.get(i) != now.texts.get(i) {
                text(&now.texts[i].0)?;
                enabled(now.texts[i].1)?;
            }
        }
        // After a click Windows has ticked or unticked the item by itself: write them all again.
        if was.ticks != now.ticks || clicked {
            for (item, on) in [&self.skip, &self.hide, &self.autostart].into_iter().zip(now.ticks) {
                item.set_checked(on)?;
            }
        }
        if was.profiles != now.profiles || clicked {
            Self::fill(app, &self.profiles, &now.profiles)?;
        }
        if was.layouts != now.layouts || clicked {
            Self::fill(app, &self.layouts, &now.layouts)?;
        }
        if was.update != now.update {
            if let Some((text, enabled)) = &now.update {
                self.update.set_text(text)?;
                self.update.set_enabled(*enabled)?;
            }
            match (&was.update, &now.update) {
                (None, Some(_)) => self.menu.insert(&self.update, 0)?,
                (Some(_), None) => self.menu.remove(&self.update)?,
                _ => {}
            }
        }
        Ok(())
    }
}

pub fn build(app: &AppHandle, suite: &Arc<Suite>) -> tauri::Result<()> {
    let item = |id: &str| MenuItem::with_id(app, id, "", false, None::<&str>);
    let tick = |id: &str| CheckMenuItem::with_id(app, id, "", false, false, None::<&str>);
    let sep = || PredefinedMenuItem::separator(app);
    let items = Items {
        menu: Menu::new(app)?,
        update: item("update")?,
        open: item("open")?,
        obs: item("obs")?,
        discord: item("discord")?,
        bot: item("bot")?,
        start_all: item("start-all")?,
        skip: tick("skip-next")?,
        profiles: Submenu::with_id(app, "profiles", "", false)?,
        layouts: Submenu::with_id(app, "layouts", "", false)?,
        hide: tick("hide")?,
        autostart: tick("autostart")?,
        quit: item("quit")?,
    };
    let (s1, s2, s3, s4) = (sep()?, sep()?, sep()?, sep()?);
    let order: [&dyn IsMenuItem<Wry>; 15] = [
        &items.open, &s1, &items.obs, &items.discord, &items.bot, &s2, &items.layouts, &items.hide, &s3,
        &items.start_all, &items.skip, &items.profiles, &s4, &items.autostart, &items.quit,
    ];
    items.menu.append_items(&order)?;

    let clicked = Arc::new(AtomicBool::new(false));
    let (c, s) = (clicked.clone(), suite.clone());
    let tray = TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().ok_or(tauri::Error::AssetNotFound("icon".into()))?)
        .tooltip("Kosmik Suite")
        .menu(&items.menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                window::open(tray.app_handle(), None);
            }
        })
        .on_menu_event(move |app, event| {
            click(app, &s, event.id().as_ref());
            c.store(true, Ordering::SeqCst);
        })
        .build(app)?;

    let (app, suite) = (app.clone(), suite.clone());
    tauri::async_runtime::spawn(async move {
        let mut was = Shown::default();
        loop {
            let again = clicked.swap(false, Ordering::SeqCst);
            let now = look(&suite);
            if now != was || again {
                if now.tip != was.tip {
                    let _ = tray.set_tooltip(Some(&now.tip));
                }
                if let Err(e) = items.write(&app, &was, &now, again) {
                    log::line(format!("tray menu: {e}"));
                }
                was = now;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    Ok(())
}

fn click(app: &AppHandle, suite: &Arc<Suite>, id: &str) {
    let h = suite.parts.handles();
    match id {
        "open" => window::open(app, None),
        // The window asks first when something is live.
        "update" => window::open(app, Some("settings")),
        "hide" => {
            if let Some(v) = h.voice {
                v.server.set_hidden(!v.server.hidden());
            }
        }
        // OBS first, then the programs. A refusal is kept for the Programs page, which opens to show it.
        "start-all" => {
            if let Some(Err(e)) = h.stagehand.map(|p| p.engine.start_everything_noted()) {
                log::line(format!("start everything from the tray: {e:?}"));
                window::open(app, Some("stagehand"));
            }
        }
        "skip-next" => {
            if let Some(p) = h.stagehand {
                p.engine.set_skip_next(!p.engine.skip_next());
            }
        }
        "autostart" => {
            if let Some(d) = suite.desktop() {
                d.set_autostart(!d.autostart());
            }
        }
        "quit" => quit(app),
        _ => {
            if let (Some(p), Some(wanted)) = (&h.stagehand, id.strip_prefix("profile:")) {
                if let Err(e) = p.config.update(|c| c.set_active(wanted)) {
                    log::line(format!("profile {wanted}: {e:?}"));
                }
            }
            if let (Some(l), Some(target)) = (&h.layouts, id.strip_prefix("lock:")) {
                let (c, target) = (l.controller.clone(), target.to_string());
                tauri::async_runtime::spawn(async move { c.set_lock((!target.is_empty()).then_some(target.as_str())).await });
            }
        }
    }
}
