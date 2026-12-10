#![forbid(unsafe_code)]
//! Flashboard's Tauri shell (`docs/dashboard/DESIGN.md` 5.2): window, tray, notifications
//! and the commands. Wiring only; every decision lives in `jev-usage-core` and every
//! adapter in `jev-usage-io`.

pub mod app;
/// The autostart entry, shared with Flashboard native.
pub use jev_usage_io::autostart;
pub mod browser;
pub mod bus;
pub mod chat_choices;
pub mod chat_watch;
pub mod cli;
pub mod commands;
pub mod events;
pub mod hardening;
pub use jev_usage_io::localtime;
pub mod login_path;
pub use jev_usage_io::notifier;
pub mod tray;
pub mod tray_icon;
pub mod window;

/// Starts Flashboard and returns when it exits.
pub fn run() {
    login_path::adopt();
    app::run();
}
