//! The sheet's commands as GPUI actions. Their default keys live in `flashboard-command`'s
//! catalog (context `ChangesSheet`), which is what the palette, the cheatsheet and Settings ›
//! Keyboard read; the sheet answers the actions.

#[allow(clippy::disallowed_types, missing_docs)]
mod actions {
    use gpui::actions;

    actions!(changes, [NextFile, PreviousFile, MarkViewed, NextUnviewed, PreviousCommit, NextCommit, CycleScope, ToggleFile, Close, Merge, CommentLine, ExtendComment, SendComments]);
}
pub use actions::*;

/// The key context the sheet sets, in which these commands are bound.
pub const CONTEXT: &str = "ChangesSheet";
