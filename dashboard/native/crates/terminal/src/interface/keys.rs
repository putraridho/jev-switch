//! The panel's commands as GPUI actions. Their default keys live in `flashboard-command`'s
//! catalog (context `Terminal` for the ones that work only inside the panel); the panel and
//! the shell answer the actions.

#[allow(clippy::disallowed_types, missing_docs)]
mod actions {
    use gpui::actions;

    actions!(terminal, [Toggle, NewTab, PreviousTab, NextTab, Copy, Paste, AddToMessage]);
}
pub use actions::*;

/// The key context the panel sets while it is on screen.
pub const CONTEXT: &str = "Terminal";
