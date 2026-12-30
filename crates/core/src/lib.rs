//! What every part of Kosmik Suite shares: the one OBS connection, the one hotkeys file, the log and
//! the look of the pages. Each part (voice, layouts, stagehand, control) is its own crate on top.

pub mod connection;
pub mod files;
pub mod hotkeys;
pub mod js;
pub mod link;
pub mod log;
pub mod obs;
pub mod ui;

#[cfg(any(test, feature = "testing"))]
pub mod fake_obs;
