//! The look every page shares (kosmik-ui.css and .js), and who may show a page inside another one.

use std::sync::OnceLock;

/// Where the app's own window page is served, e.g. "http://127.0.0.1:7428".
static WINDOW: OnceLock<String> = OnceLock::new();

pub fn set_window_origin(origin: &str) {
    let _ = WINDOW.set(origin.to_string());
}

/// Content-Security-Policy value: only the app's window (and, with `own`, the page's own server) may frame it.
pub fn frame_ancestors(own: bool) -> String {
    let list: Vec<&str> = own.then_some("'self'").into_iter().chain(WINDOW.get().map(String::as_str)).collect();
    format!("frame-ancestors {}", if list.is_empty() { "'none'".into() } else { list.join(" ") })
}

/// "kosmik-ui.css" / "kosmik-ui.js", built into the program.
pub fn file(name: &str) -> Option<&'static [u8]> {
    match name {
        "kosmik-ui.css" => Some(include_bytes!("../ui/kosmik-ui.css")),
        "kosmik-ui.js" => Some(include_bytes!("../ui/kosmik-ui.js")),
        _ => None,
    }
}
