//! Chat's composer commands as GPUI actions. Their default keys live in `flashboard-command`'s
//! catalog (Composer group, context `Chat`); the screen answers them, and the composer answers
//! the same keys itself while its box has focus (the text area's own bindings are deeper in the
//! key context, so they would take Ctrl C and ↑ first).

#[allow(clippy::disallowed_types, missing_docs)]
mod actions {
    use gpui::actions;

    actions!(chat_composer, [AttachFiles, ChooseModel, StopTurn, EditLast, Dictate]);
}
pub use actions::*;

/// The side chat's key.
#[allow(clippy::disallowed_types, missing_docs)]
pub mod side {
    use gpui::actions;

    actions!(chat_side, [ToggleSideChat]);
}

/// The transcript's turn keys: `[` and `]` jump to the previous and the next turn's message.
#[allow(clippy::disallowed_types, missing_docs)]
pub mod transcript {
    use gpui::actions;

    actions!(chat_transcript, [PreviousTurn, NextTurn]);
}

/// The key context the Chat screen sets, in which these commands are bound.
pub const CONTEXT: &str = "Chat";

/// Whether `keystroke` is one of the keys `action` has in the keymap (so a remapped key
/// works, and the old one no longer does). Compared as the same press, since Ctrl held off a
/// Mac reads as Mod while the catalog writes Ctrl C as `ctrl-c`.
pub fn pressed(cx: &gpui::App, action: &str, keystroke: &gpui::Keystroke) -> bool {
    let keymap = command::keymap(cx);
    let platform = keymap.platform();
    command::interface::record::stroke_of(keystroke, platform).is_some_and(|stroke| keymap.of(action).any(|binding| binding.stroke.same_press(&stroke, platform)))
}

/// The worktree's commands (Branch block, menu, palette).
#[allow(clippy::disallowed_types, missing_docs)]
pub mod worktree {
    use gpui::actions;

    actions!(chat_worktree, [ReviewChanges, ForkSession, MergeIntoBase, UpdateFromBase, RemoveWorktree, OpenWorktree, CopyWorktreePath, RenameBranch]);
}

/// The commands on a turn: rewind, fork, undo (single keys, never while typing).
#[allow(clippy::disallowed_types, missing_docs)]
pub mod turns {
    use gpui::actions;

    actions!(chat_turns, [RewindHere, ForkHere, UndoEdits, RestoreTurns]);
}

/// The merge sheet's keys.
#[allow(clippy::disallowed_types, missing_docs)]
pub mod merge {
    use gpui::actions;

    actions!(chat_merge, [PickMerge, PickChanges, PickPullRequest, ToggleRemove, Run, Cancel]);
}

/// The rewind bar's keys.
#[allow(clippy::disallowed_types, missing_docs)]
pub mod rewind {
    use gpui::actions;

    actions!(chat_rewind, [Go, Fork, Cancel]);
}
