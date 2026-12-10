//! Chat's composer commands as GPUI actions. Their default keys live in `flashboard-command`'s
//! catalog (Composer group, context `Chat`); the screen answers them, and the composer answers
//! the same keys itself while its box has focus (the text area's own bindings are deeper in the
//! key context, so they would take Ctrl C and ↑ first).

#[allow(clippy::disallowed_types, missing_docs)]
mod actions {
    use gpui::actions;

    actions!(chat_composer, [AttachFiles, ChooseModel, StopTurn, EditLast]);
}
pub use actions::*;

/// The key context the Chat screen sets, in which these commands are bound.
pub const CONTEXT: &str = "Chat";
