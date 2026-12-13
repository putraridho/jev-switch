//! Flashboard in a native GPUI window: the shell around every page. The shell owns the
//! window, the header (brand, the waiting count, the nav pills) and which page is on screen;
//! each page is its own crate's view.

pub mod appearance;
pub mod bench;
pub mod crash_log;
#[cfg(feature = "probe")]
pub mod probe;
pub mod exit;
pub mod instance;
pub mod keymap;
pub mod nav;
pub mod notify;
pub mod phone;
pub mod services;
pub mod shell;
pub mod sidebar;
pub mod sidepane;
pub mod terminal;
pub mod text_check;
pub mod tray;
pub mod updater;
pub mod window;
pub mod zoom;
