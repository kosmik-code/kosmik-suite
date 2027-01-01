//! A small log: stderr plus a file in the data folder, since the tray app has no console. The files of
//! the last starts are kept beside it (name.1.log is the one before). Never write secrets here.

use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

static FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// Files of earlier starts that are kept.
const OLD: usize = 6;

pub fn to_file(path: &Path) {
    for n in (0..OLD).rev() {
        let of = |n: usize| if n == 0 { path.to_path_buf() } else { path.with_extension(format!("{n}.log")) };
        // Renaming replaces the oldest. A missing one is fine.
        let _ = std::fs::rename(of(n), of(n + 1));
    }
    if let Ok(f) = std::fs::File::create(path) {
        *FILE.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }
}

pub fn line(msg: impl std::fmt::Display) {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    let text = format!("[{:04}-{:02}-{:02} {:02}:{:02}:{:02}] {msg}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    eprintln!("{text}");
    if let Some(f) = FILE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = writeln!(f, "{text}");
    }
}

#[test]
fn the_last_seven_files_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.log");
    for n in 0..9 {
        to_file(&path);
        line(format!("start {n}"));
    }
    *FILE.lock().unwrap() = None;
    let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 7);
    assert!(read("a.log").contains("start 8") && read("a.1.log").contains("start 7") && read("a.6.log").contains("start 2"));
}
