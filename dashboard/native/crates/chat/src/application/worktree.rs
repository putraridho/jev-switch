//! The ports for a session's own worktree, rewind and fork. Each is small: the Branch block
//! reads [`WorktreeHome`], the merge sheet runs [`WorktreeActions`], and the transcript's
//! rewind bar uses [`Rewind`]. What git or the service does slowly comes back as a future, so
//! the UI thread never waits.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use changes::application::worktrees::{Merged, WorktreeError};
use changes::domain::worktree::{Choosing, Merge, MergeChoice, MenuAction, Where, WorktreeView};

use crate::domain::rewind::{Forked, Plan, RewindError, Rewound, Undone};
use crate::domain::transcript::SessionId;

/// An action that takes a while and may be refused.
pub type Done<T, E> = Pin<Box<dyn Future<Output = Result<T, E>> + Send>>;

/// The open session's worktree as the rail shows it.
pub trait WorktreeHome {
    /// The Branch block's facts for the open session; `None` when the app should show the
    /// plain branch block (an adapter that knows nothing of worktrees).
    fn view(&self) -> Option<WorktreeView>;

    /// What a new, empty session chooses in the rail before its first send; `None` when it
    /// has no choice (not a git folder, or the session has turns).
    fn choosing(&self) -> Option<Choosing> {
        None
    }

    /// Chooses where the open, empty session works.
    fn choose(&self, _: Where) {}

    /// Ticks or unticks bringing the folder's uncommitted files along.
    fn toggle_bring(&self) {}

    /// The merge sheet's facts; `None` when there is nothing to merge.
    fn merge_sheet(&self) -> Option<Merge>;

    /// The worktree's folder, for "Open in …" and "Copy worktree path".
    fn path(&self) -> Option<PathBuf> {
        None
    }

    /// The line saying the open session's worktree was removed, so it runs in your folder now;
    /// `None` for any other session.
    fn gone(&self) -> Option<String> {
        None
    }

    /// Whether the adapter can do a menu action; the menu leaves out the ones it can't.
    fn supports(&self, _: MenuAction) -> bool {
        true
    }

    /// Resolves with `true` whenever background worktree facts or multi-repo rows changed.
    fn changed(&self) -> crate::application::ports::Changed {
        Box::pin(std::future::pending())
    }
}

/// What the Branch block's buttons do to git. Each leaves both folders as they were when it
/// fails.
pub trait WorktreeActions {
    /// Merges by `choice`; with `remove`, removes the worktree after.
    fn merge(&self, choice: MergeChoice, remove: bool) -> Done<Merged, WorktreeError>;

    /// Removes the worktree's folder (never the branch).
    fn remove(&self) -> Done<(), WorktreeError>;

    /// Makes the worktree again from its branch.
    fn recreate(&self) -> Done<(), WorktreeError>;
}

/// What a rewind, an undo or a fork left in the transcript, for the notes between turns.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Notes {
    /// Turns were rewound.
    pub rewound: Option<Rewound>,
    /// The last turn's edits were undone.
    pub undone: Option<Undone>,
    /// This session was forked from another.
    pub forked: Option<Forked>,
}

/// Going back to just before one of your messages.
pub trait Rewind {
    /// What rewinding to before turn `turn` (from 0) would do.
    fn plan(&self, turn: usize) -> Result<Plan, RewindError>;

    /// Rewinds the open session to before turn `turn`.
    fn rewind(&self, turn: usize) -> Done<Rewound, RewindError>;

    /// Brings the rewound turns back (until you send).
    fn restore(&self) -> Done<(), RewindError>;

    /// Forks a new session from before turn `turn`, or after the last turn with `None`; the new
    /// session is opened.
    fn fork(&self, turn: Option<usize>) -> Done<SessionId, RewindError>;

    /// Forks the turns the last rewind took out into a new session, which is opened; this
    /// session stays rewound.
    fn fork_rewound(&self) -> Done<SessionId, RewindError> {
        self.fork(None)
    }

    /// Undoes the last turn's file edits and keeps the conversation.
    fn undo(&self) -> Done<Undone, RewindError>;

    /// Puts the undone edits back.
    fn redo(&self) -> Done<(), RewindError>;

    /// Whether the last turn's edits can be undone now.
    fn can_undo(&self) -> bool {
        false
    }

    /// Whether this adapter can rewind and fork at all (else the outline and the turn's
    /// toolbar do not offer them).
    fn can_rewind(&self) -> bool {
        false
    }

    /// The notes to draw between turns.
    fn notes(&self) -> Notes {
        Notes::default()
    }
}

/// The design's frames of worktrees, rewind and fork: what the samples open Chat in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frame {
    /// W2: the Branch block with its worktree.
    Branch,
    /// W9: the ⋯ menu open, the keys on the second item.
    Menu,
    /// W3: a new session choosing where it works.
    New,
    /// W4: the merge sheet.
    Merge,
    /// W5: the merge sheet when main moved on.
    MergeBehind,
    /// R1: hovering your message: the turn's toolbar.
    Tools,
    /// R2: the outline's card with Rewind and Fork on the focused row.
    Outline,
    /// R3: the rewind bar.
    Preview,
    /// R3b: the rewind bar when you changed a file since.
    PreviewOutside,
    /// R5: after the rewind.
    Done,
    /// R6: a fork.
    Fork,
    /// R7: after an undo.
    Undo,
    /// N1: a rerouted turn.
    Reroute,
    /// N2: the set-aside answer open.
    RerouteOpen,
    /// N4: nobody else could take the turn.
    RerouteKept,
    /// MR1: a new session across two repositories, choosing where it works.
    MultiNew,
    /// MR3: a session across two repositories: the Working in block.
    Multi,
    /// MR4: its ⋯ menu.
    MultiMenu,
    /// MR5: the merge sheet over both repositories.
    MultiMerge,
    /// MR6: the merge sheet when one repository's main moved on.
    MultiMergeBehind,
}

impl Frame {
    /// Every frame with its name on the command line.
    pub const ALL: [(Self, &'static str); 20] = [
        (Self::Branch, "branch"),
        (Self::Menu, "menu"),
        (Self::New, "new"),
        (Self::Merge, "merge"),
        (Self::MergeBehind, "merge-behind"),
        (Self::Tools, "tools"),
        (Self::Outline, "outline"),
        (Self::Preview, "preview"),
        (Self::PreviewOutside, "preview-outside"),
        (Self::Done, "done"),
        (Self::Fork, "fork"),
        (Self::Undo, "undo"),
        (Self::Reroute, "reroute"),
        (Self::RerouteOpen, "reroute-open"),
        (Self::RerouteKept, "reroute-kept"),
        (Self::MultiNew, "multi-new"),
        (Self::Multi, "multi"),
        (Self::MultiMenu, "multi-menu"),
        (Self::MultiMerge, "multi-merge"),
        (Self::MultiMergeBehind, "multi-merge-behind"),
    ];

    /// Reads a name from [`Self::ALL`].
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, known)| known.eq_ignore_ascii_case(name)).map(|(frame, _)| *frame)
    }
}
