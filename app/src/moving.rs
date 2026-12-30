//! Bringing in the settings of the four programs the suite replaces. Their folders are only read:
//! everything is copied, so an old program still works if it is opened again.

use kosmik_core::files::{read_json, write_json_atomic};
use kosmik_core::log;
use kosmik_stagehand::procs::{Os, Proc, WinOs};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct Old {
    /// Where their settings folders are (%APPDATA%).
    pub folder: PathBuf,
    /// Whether to close them and take them out of Windows' startup list (not while developing).
    pub live: bool,
}

struct Program {
    part: &'static str,
    /// Settings folder, and entry in the startup list.
    name: &'static str,
    exe: &'static str,
    port: u16,
    /// The settings file, and the list in it worth counting.
    file: &'static str,
    items: &'static str,
}

/// Programs (Stagehand) first: it could start the others again when they close.
const PROGRAMS: [Program; 4] = [
    Program { part: "stagehand", name: "Kosmik Stagehand", exe: "kosmik-stagehand.exe", port: 7431, file: "config.json", items: "apps" },
    Program { part: "control", name: "Kosmik Control", exe: "kosmik-control.exe", port: 7450, file: "control.json", items: "presets" },
    Program { part: "layouts", name: "Kosmik Layouts", exe: "kosmik-layouts.exe", port: 7430, file: "profiles.json", items: "profiles" },
    Program { part: "voice", name: "Kosmik Voice", exe: "kosmik-voice.exe", port: 7429, file: "config.json", items: "presets" },
];

/// Not settings, or brought in on their own.
const LEAVE: [&str; 4] = ["app-first-run.done", "updated.flag", "hotkeys.json", "obs-connection.json"];

fn is_ours(path: &str) -> bool {
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    PROGRAMS.iter().any(|p| p.exe == exe)
}

fn found(old: &Old, p: &Program) -> bool {
    old.folder.join(p.name).join(p.file).is_file()
}

/// What was found: [{ id, name, count }].
pub fn list(old: &Old) -> Value {
    Value::Array(PROGRAMS.iter().rev().filter(|p| found(old, p)).map(|p| {
        let doc = read_json(&old.folder.join(p.name).join(p.file));
        let count = match &doc[p.items] {
            Value::Array(a) if p.part == "stagehand" => a.iter().filter(|a| !is_ours(a["path"].as_str().unwrap_or(""))).count(),
            Value::Array(a) => a.len(),
            Value::Object(o) => o.len(),
            _ => 0,
        };
        json!({ "id": p.part, "name": p.name, "count": count })
    }).collect())
}

fn running(os: &WinOs, which: &[&Program]) -> Vec<Proc> {
    os.processes().into_iter().filter(|p| which.iter().any(|w| p.exe.eq_ignore_ascii_case(w.exe))).collect()
}

pub fn obs_open() -> bool {
    WinOs::default().processes().iter().any(|p| ["obs64.exe", "obs32.exe", "obs.exe"].iter().any(|o| p.exe.eq_ignore_ascii_case(o)))
}

fn port_taken(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(300)).is_ok()
}

/// Closes these old programs. They have no windows, and write their settings in one step, so ending
/// them loses nothing.
fn close(which: &[&Program]) -> Result<(), &'static str> {
    let os = WinOs::default();
    for w in which {
        for p in running(&os, &[w]) {
            if let Some(path) = &p.path {
                let done = os.kill(p.pid, path);
                log::line(format!("[move] {} {}", if done { "closed" } else { "could not close" }, w.name));
            }
        }
    }
    let until = Instant::now() + Duration::from_secs(6);
    // One whose path can't be read is the helper of an administrator program: it ends with that program.
    while running(&os, which).iter().any(|p| p.path.is_some()) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(150));
    }
    if which.iter().any(|w| port_taken(w.port)) { Err("still_open") } else { Ok(()) }
}

/// Closes the old program that has this part's address.
pub fn take_over(old: &Old, part: &str) -> Result<(), &'static str> {
    let p = PROGRAMS.iter().find(|p| p.part == part).ok_or("invalid")?;
    if !old.live || running(&WinOs::default(), &[p]).is_empty() {
        return Err("not_ours");
    }
    // The old Programs would open it again if it was set to.
    let mut which = vec![p];
    if part != "stagehand" && !running(&WinOs::default(), &[&PROGRAMS[0]]).is_empty() {
        which.insert(0, &PROGRAMS[0]);
    }
    close(&which)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let text = name.to_string_lossy().to_lowercase();
        if LEAVE.contains(&text.as_str()) || text.ends_with(".log") || text.ends_with(".tmp") {
            continue;
        }
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to.join(name))?;
        } else {
            std::fs::copy(entry.path(), to.join(name))?;
        }
    }
    Ok(())
}

/// The suite is these programs now, so Programs must not start them any more.
fn without_ours(config: &mut Value) {
    let Some(apps) = config["apps"].as_array_mut() else { return };
    let mut gone = Vec::new();
    apps.retain(|a| {
        let ours = is_ours(a["path"].as_str().unwrap_or(""));
        if ours {
            gone.push(a["id"].clone());
        }
        !ours
    });
    for p in config["profiles"].as_array_mut().into_iter().flatten() {
        if let Some(list) = p["apps"].as_array_mut() {
            list.retain(|id| !gone.contains(id));
        }
    }
}

/// Every old hotkeys.json in one, under "part.id".
fn hotkeys(old: &Old) -> Map<String, Value> {
    let mut all = Map::new();
    for p in &PROGRAMS {
        if let Value::Object(keys) = read_json(&old.folder.join(p.name).join("hotkeys.json")) {
            all.extend(keys.into_iter().filter(|(_, k)| k.is_string()).map(|(id, k)| (format!("{}.{id}", p.part), k)));
        }
    }
    all
}

/// Copies the old settings into the suite's folder `dir`, whose parts must not be running. What was
/// there goes to a backup folder. Returns the saved OBS connection, if there was one.
pub fn bring_in(old: &Old, dir: &Path) -> Result<Option<Value>, &'static str> {
    let which: Vec<&Program> = PROGRAMS.iter().filter(|p| found(old, p)).collect();
    if which.is_empty() {
        return Err("nothing_found");
    }
    if old.live {
        close(&PROGRAMS.iter().collect::<Vec<_>>())?;
    }
    let failed = |e: std::io::Error| {
        log::line(format!("[move] {e}"));
        "move_failed"
    };
    // Everything is copied first; only then does anything in the suite's folder change.
    let staged = dir.join("moving");
    if staged.exists() {
        std::fs::remove_dir_all(&staged).map_err(failed)?;
    }
    for p in &which {
        let to = staged.join(p.part);
        copy_dir(&old.folder.join(p.name), &to).map_err(failed)?;
        if p.part == "stagehand" {
            let file = to.join(p.file);
            let mut config = read_json(&file);
            // An unreadable file is left as it is: the part itself deals with it.
            if config.is_object() {
                without_ours(&mut config);
                write_json_atomic(&file, &config).map_err(failed)?;
            }
        }
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let backup = dir.join(format!("backup-{stamp}"));
    let mut changes: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut swap = || -> std::io::Result<()> {
        let mut to_place: Vec<&str> = which.iter().map(|p| p.part).collect();
        let keys = hotkeys(old);
        if !keys.is_empty() {
            write_json_atomic(&staged.join("hotkeys.json"), &Value::Object(keys))?;
            to_place.push("hotkeys.json");
        }
        for name in to_place {
            let place = dir.join(name);
            if place.exists() {
                std::fs::create_dir_all(&backup)?;
                std::fs::rename(&place, backup.join(name))?;
                changes.push((backup.join(name), place.clone()));
            }
            std::fs::rename(staged.join(name), &place)?;
            changes.push((place, staged.join(name)));
        }
        Ok(())
    };
    if let Err(e) = swap() {
        // Back to how it was, last change first.
        for (from, to) in changes.into_iter().rev() {
            let _ = std::fs::rename(from, to);
        }
        return Err(failed(e));
    }
    let _ = std::fs::remove_dir_all(&staged);
    if old.live {
        for p in &PROGRAMS {
            forget_startup(p.name);
        }
    }
    log::line(format!("[move] brought in: {}", which.iter().map(|p| p.name).collect::<Vec<_>>().join(", ")));
    let obs = read_json(&old.folder.join("Kosmik Layouts").join("obs-connection.json"));
    Ok(obs.is_object().then_some(obs))
}

/// Takes a program out of what starts with Windows for this user.
fn forget_startup(name: &str) {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyValueW};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    for key in [r"Software\Microsoft\Windows\CurrentVersion\Run", r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"] {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr()) };
    }
}
