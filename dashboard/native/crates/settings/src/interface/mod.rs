//! The Settings screen: the nav, the pages and their pieces.

mod appearance;
mod diagnostics;
mod entries;
mod keyboard;
mod limits;
mod mcp;
mod nav;
mod parts;
mod permissions;
mod phone;
mod providers;
mod reset;
mod search;
pub mod setup;
mod skills;
pub mod screen;
mod startup;
mod updates;
mod workspace;

pub use appearance::forced;

/// Settings' keys: Escape closes the dialog, then the picker, then goes back to the index.
/// The action's name says what it does.
#[allow(clippy::disallowed_types, missing_docs)]
pub mod keys {
    use gpui::{actions, App, KeyBinding};

    actions!(settings, [Back, FocusSearch]);

    /// The key context of the Settings screen.
    pub const SCREEN: &str = "Settings";

    /// Binds Settings' fixed keys: Escape goes back. "Search settings" is a command, so the
    /// keymap in `flashboard-command` binds it.
    pub fn bind(cx: &mut App) {
        cx.bind_keys([KeyBinding::new("escape", Back, Some(SCREEN))]);
    }
}
