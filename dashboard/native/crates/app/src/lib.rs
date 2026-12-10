//! Flashboard in a native GPUI window: the shell around every page. The shell owns the
//! window, the header (brand, the waiting count, the nav pills) and which page is on screen;
//! each page is its own crate's view.

pub mod bench;
pub mod instance;
pub mod keymap;
pub mod nav;
pub mod notify;
pub mod services;
pub mod shell;
pub mod tray;
pub mod window;
