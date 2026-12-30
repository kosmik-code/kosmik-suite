//! The language of the tray and the messages: the one picked in the window, else Windows' own.

use kosmik_suite::Suite;
use std::sync::{Arc, OnceLock, Weak};

static SUITE: OnceLock<Weak<Suite>> = OnceLock::new();

pub fn follow(suite: &Arc<Suite>) {
    let _ = SUITE.set(Arc::downgrade(suite));
}

pub fn spanish() -> bool {
    match SUITE.get().and_then(Weak::upgrade).map(|s| s.settings()["lang"].clone()) {
        Some(l) if l == "es" => true,
        Some(l) if l == "en" => false,
        // LANG_SPANISH is primary language 0x0a.
        _ => (unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff) == 0x0a,
    }
}

pub fn say(en: &'static str, es: &'static str) -> &'static str {
    if spanish() { es } else { en }
}
