//! Which game is running: poll the Windows process list and pick the profile whose game started last.
//! Cheap (one process snapshot a second, about a millisecond each), no admin rights, no injection. Same rules as
//! src/games.js; the process list comes from the Windows API instead of `tasklist`.

use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn wide_to_string(w: &[u16]) -> String {
    let end = w.iter().position(|c| *c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end])
}

/// (process id, lower-case executable name) of every running process.
fn snapshot() -> std::io::Result<Vec<(u32, String)>> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    let mut all = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error());
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut entry) != 0;
        while ok {
            let name = wide_to_string(&entry.szExeFile).to_lowercase();
            if !name.is_empty() {
                all.push((entry.th32ProcessID, name));
            }
            ok = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
    }
    Ok(all)
}

/// Lower-case executable names of every running process.
pub fn list_processes() -> std::io::Result<HashSet<String>> {
    Ok(snapshot()?.into_iter().map(|(_, name)| name).collect())
}

/// Programs that have a window open. Names come from the process list, so games that refuse to be opened are here too.
pub fn list_windowed() -> std::io::Result<HashSet<String>> {
    let pids: HashSet<u32> = main_windows().into_iter().map(|(pid, _)| pid).collect();
    Ok(snapshot()?.into_iter().filter(|(pid, _)| pids.contains(pid)).map(|(_, name)| name).collect())
}

/// (process id, title) of every visible, titled main window. Minimised ones count.
fn main_windows() -> Vec<(u32, String)> {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
    };

    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let found = unsafe { &mut *(lparam as *mut Vec<(u32, String)>) };
        unsafe {
            if IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() || (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW) != 0 {
                return 1;
            }
            let mut title = [0u16; 512];
            let n = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            if n <= 0 {
                return 1;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            found.push((pid, String::from_utf16_lossy(&title[..n as usize])));
        }
        1
    }

    let mut found: Vec<(u32, String)> = Vec::new();
    unsafe { EnumWindows(Some(each), &mut found as *mut _ as LPARAM) };
    found
}

/// Apps with a visible, titled main window (for the "pick the game" list): [{ exe, title }] by exe.
pub fn list_windowed_apps() -> Vec<Value> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};

    let mut seen: HashMap<String, String> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for (pid, title) in main_windows() {
        let exe = unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                continue;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0;
            CloseHandle(h);
            if !ok {
                continue;
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
        };
        if exe.is_empty() || seen.contains_key(&exe) {
            continue;
        }
        seen.insert(exe.clone(), crate::js::utf16_take(&title, 80));
        order.push(exe);
    }
    order.sort();
    order
        .into_iter()
        .map(|exe| {
            let title = seen[&exe].clone();
            json!({ "exe": exe, "title": title })
        })
        .collect()
}

/// The profile whose game started most recently; None when none is running. Window focus plays no part,
/// so alt-tabbing to an idle game left open in the background never switches anything. Ties (e.g.
/// everything already running when the app starts) go to the profile listed first.
pub fn match_profile<'a>(profiles: &'a [Value], running: &HashSet<String>, first_seen: &HashMap<String, u64>) -> Option<&'a Value> {
    let mut best = None;
    let mut best_at: Option<u64> = None;
    for p in profiles {
        let seen: Vec<String> = p["processes"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(str::to_lowercase).filter(|exe| running.contains(exe)).collect();
        if seen.is_empty() {
            continue;
        }
        let at = seen.iter().map(|exe| first_seen.get(exe).copied().unwrap_or(0)).max().unwrap_or(0);
        if best_at.is_none_or(|b| at > b) {
            best = Some(p);
            best_at = Some(at);
        }
    }
    best
}

pub type ListFn = Arc<dyn Fn() -> std::io::Result<HashSet<String>> + Send + Sync>;
pub type ProfilesFn = Arc<dyn Fn() -> Vec<Value> + Send + Sync>;
type Listener = Arc<dyn Fn(Option<String>) + Send + Sync>;
type PollListener = Arc<dyn Fn(&HashSet<String>) + Send + Sync>;

/// How long a window has to have been there before its absence means anything: a splash screen closes too.
const SETTLED_MS: u64 = 10_000;
/// How long it has to be gone: changing resolution can make a game open its window again.
const GONE_MS: u64 = 5_000;

/// Since when a program has had a window, and when it was last there.
#[derive(Clone, Copy)]
struct Window {
    first: u64,
    last: u64,
}

impl Window {
    fn closed(&self, now: u64) -> bool {
        self.last - self.first >= SETTLED_MS && now.saturating_sub(self.last) >= GONE_MS
    }
}

/// Takes out the programs whose window closed while the program itself stays behind: some games need a good while
/// to end, and others never do. One that never had a window counts for as long as it runs.
fn without_closed(running: &HashSet<String>, windowed: &HashSet<String>, windows: &mut HashMap<String, Window>, now: u64) -> HashSet<String> {
    windows.retain(|exe, _| running.contains(exe));
    for exe in windowed {
        let w = windows.entry(exe.clone()).or_insert(Window { first: now, last: now });
        if w.closed(now) {
            w.first = now; // opened again
        }
        w.last = now;
    }
    running.iter().filter(|exe| !windows.get(*exe).is_some_and(|w| w.closed(now))).cloned().collect()
}

struct WatchState {
    /// None until the first poll (JS: undefined), then the matching profile id or None.
    current: Option<Option<String>>,
    first_seen: HashMap<String, u64>,
    windows: HashMap<String, Window>,
    polls: u64,
}

/// Calls its listeners with the matching profile id (or None) whenever it changes.
pub struct GameWatcher {
    get_profiles: ProfilesFn,
    list: ListFn,
    /// Programs with a window open. Without it, a game counts as open until its program ends.
    windowed: Option<ListFn>,
    interval: Duration,
    st: Mutex<WatchState>,
    listeners: Mutex<Vec<Listener>>,
    polled: Mutex<Vec<PollListener>>,
    task: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl GameWatcher {
    pub fn new(get_profiles: ProfilesFn, list: ListFn, windowed: Option<ListFn>, interval: Duration) -> Arc<GameWatcher> {
        Arc::new(GameWatcher {
            get_profiles,
            list,
            windowed,
            interval,
            st: Mutex::new(WatchState { current: None, first_seen: HashMap::new(), windows: HashMap::new(), polls: 0 }),
            listeners: Mutex::new(Vec::new()),
            polled: Mutex::new(Vec::new()),
            task: Mutex::new(None),
        })
    }

    pub fn on_change(&self, f: impl Fn(Option<String>) + Send + Sync + 'static) {
        self.listeners.lock().unwrap_or_else(|e| e.into_inner()).push(Arc::new(f));
    }

    /// Called with the full process list after every successful poll (the app uses it to spot OBS).
    pub fn on_poll(&self, f: impl Fn(&HashSet<String>) + Send + Sync + 'static) {
        self.polled.lock().unwrap_or_else(|e| e.into_inner()).push(Arc::new(f));
    }

    /// One poll. The process list is read on a blocking thread.
    pub async fn tick(&self) {
        let list = self.list.clone();
        let profiles = (self.get_profiles)();
        let games: HashSet<String> = profiles.iter().flat_map(|p| p["processes"].as_array().into_iter().flatten()).filter_map(|x| x.as_str()).map(str::to_lowercase).collect();
        let windowed = self.windowed.clone();
        let Ok(Ok((running, windowed))) = tokio::task::spawn_blocking(move || {
            let running = list()?;
            // Windows only matter while one of the games runs.
            let windowed = windowed.filter(|_| games.iter().any(|g| running.contains(g))).map(|f| f()).transpose()?;
            std::io::Result::Ok((running, windowed.map(|w| w.into_iter().filter(|exe| games.contains(exe)).collect::<HashSet<_>>())))
        }).await else {
            return; // a failed poll keeps the current profile
        };
        let polled = self.polled.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for f in polled {
            f(&running);
        }
        let changed = {
            let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
            // Remember when each program appeared. Whatever already runs at the first poll counts as "old" (0).
            let now = if st.polls == 0 { 0 } else { crate::js::now_ms() };
            st.polls += 1;
            let running = match &windowed {
                Some(w) => without_closed(&running, w, &mut st.windows, crate::js::now_ms()),
                None => running,
            };
            for exe in &running {
                st.first_seen.entry(exe.clone()).or_insert(now);
            }
            st.first_seen.retain(|exe, _| running.contains(exe));
            let id = match_profile(&profiles, &running, &st.first_seen).and_then(|p| p["id"].as_str()).map(String::from);
            if st.current.as_ref() != Some(&id) {
                st.current = Some(id.clone());
                Some(id)
            } else {
                None
            }
        };
        if let Some(id) = changed {
            let listeners = self.listeners.lock().unwrap_or_else(|e| e.into_inner()).clone();
            for f in listeners {
                f(id.clone());
            }
        }
    }

    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        let task = tokio::spawn(async move {
            loop {
                me.tick().await;
                tokio::time::sleep(me.interval).await;
            }
        });
        *self.task.lock().unwrap_or_else(|e| e.into_inner()) = Some(task);
    }

    pub fn stop(&self) {
        if let Some(t) = self.task.lock().unwrap_or_else(|e| e.into_inner()).take() {
            t.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> HashSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn matching_is_case_insensitive_and_ties_go_to_the_first_profile() {
        let profiles = vec![json!({ "id": "a", "processes": ["EldenRing.exe"] }), json!({ "id": "b", "processes": ["valorant.exe", "eldenring.exe"] })];
        let none = HashMap::new();
        assert_eq!(match_profile(&profiles, &set(&["eldenring.exe", "valorant.exe"]), &none).unwrap()["id"], "a");
        assert_eq!(match_profile(&profiles, &set(&["valorant.exe"]), &none).unwrap()["id"], "b");
        assert!(match_profile(&profiles, &set(&["explorer.exe"]), &none).is_none());
    }

    #[tokio::test]
    async fn the_game_started_last_wins_over_an_idle_game_in_the_background() {
        let profiles = Arc::new(Mutex::new(vec![json!({ "id": "poe", "processes": ["pathofexilesteam.exe"] }), json!({ "id": "idle", "processes": ["idlegame.exe"] })]));
        let running = Arc::new(Mutex::new(set(&["idlegame.exe"])));
        let (p, r) = (profiles.clone(), running.clone());
        let w = GameWatcher::new(Arc::new(move || p.lock().unwrap().clone()), Arc::new(move || Ok(r.lock().unwrap().clone())), None, Duration::from_secs(3));
        let changes = Arc::new(Mutex::new(Vec::new()));
        let c = changes.clone();
        w.on_change(move |id| c.lock().unwrap().push(id));
        w.tick().await; // idle game was already open when the app started
        tokio::time::sleep(Duration::from_millis(5)).await;
        *running.lock().unwrap() = set(&["idlegame.exe", "pathofexilesteam.exe"]);
        w.tick().await; // PoE starts after it
        profiles.lock().unwrap().reverse();
        w.tick().await; // list order does not matter once start times differ: still PoE
        *running.lock().unwrap() = set(&["idlegame.exe"]);
        w.tick().await; // PoE closes: back to the idle game's layout
        let got: Vec<Option<String>> = changes.lock().unwrap().clone();
        assert_eq!(got, vec![Some("idle".into()), Some("poe".into()), Some("idle".into())]);
    }

    #[test]
    fn a_game_closes_with_its_window_even_if_the_program_stays() {
        let (none, game) = (set(&[]), set(&["game.exe"]));
        let mut windows = HashMap::new();
        // Checked once a second, as the app does. True while it counted as open at every check.
        let mut open = |from: u64, to: u64, windowed: &HashSet<String>| {
            (from..to).map(|s| !without_closed(&game, windowed, &mut windows, s * 1000).is_empty()).collect::<Vec<_>>()
        };
        assert!(!open(0, 60, &none).contains(&false), "no window yet: the program is enough");
        assert!(!open(60, 63, &game).contains(&false));
        assert!(!open(63, 80, &none).contains(&false), "a splash screen that closes is not the game closing");
        assert!(!open(80, 95, &game).contains(&false));
        assert!(!open(95, 98, &none).contains(&false), "the window can go away for a moment");
        assert!(!open(98, 110, &game).contains(&false));
        assert_eq!(open(110, 116, &none), [true, true, true, true, false, false], "closed, although the program is still there");
        assert!(!open(116, 130, &none).contains(&true));
        assert!(!open(130, 150, &game).contains(&false), "opened again");
    }

    #[tokio::test]
    async fn closing_a_game_that_lingers_means_no_game_and_the_next_one_wins() {
        let profiles = vec![json!({ "id": "wuwa", "processes": ["Client-Win64-Shipping.exe"] }), json!({ "id": "deadlock", "processes": ["deadlock.exe"] })];
        let running = Arc::new(Mutex::new(set(&["client-win64-shipping.exe"])));
        let (r, n) = (running.clone(), set(&[]));
        let w = GameWatcher::new(Arc::new(move || profiles.clone()), Arc::new(move || Ok(r.lock().unwrap().clone())), Some(Arc::new(move || Ok(n.clone()))), Duration::from_secs(3));
        let changes = Arc::new(Mutex::new(Vec::new()));
        let c = changes.clone();
        w.on_change(move |id| c.lock().unwrap().push(id));
        w.tick().await;
        // Its window had been there for an hour and closed ten seconds ago.
        let now = crate::js::now_ms();
        w.st.lock().unwrap().windows.insert("client-win64-shipping.exe".into(), Window { first: now - 3_600_000, last: now - 10_000 });
        w.tick().await;
        *running.lock().unwrap() = set(&["client-win64-shipping.exe", "deadlock.exe"]);
        w.tick().await;
        let got: Vec<Option<String>> = changes.lock().unwrap().clone();
        assert_eq!(got, vec![Some("wuwa".into()), None, Some("deadlock".into())]);
    }

    #[test]
    fn the_real_window_list_is_part_of_the_process_list() {
        let windowed = list_windowed().unwrap();
        // Read after it: a program that opened in between is in both.
        let running = list_processes().unwrap();
        assert!(windowed.iter().filter(|exe| !running.contains(*exe)).count() <= 1, "{windowed:?}");
    }

    #[test]
    fn the_real_process_list_includes_this_program() {
        let names = list_processes().unwrap();
        let me = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_lowercase();
        assert!(names.contains(&me), "{me} not in the list");
    }
}
