//! The port for a session across several repositories. The rail's Working in block reads it,
//! "+ Add a repository" and the merge sheet run it. An adapter that knows nothing of it keeps
//! the defaults: one repository, and the rail as it was.

use std::path::PathBuf;

use changes::application::repos::MergedAll;
use changes::application::worktrees::WorktreeError;
use changes::domain::repos::{MultiChoosing, MultiMerge, MultiView};
use changes::domain::worktree::MergeChoice;

use super::worktree::Done;

/// The open session's repositories.
pub trait Repositories {
    /// The block of a session with two or more repositories; `None` with one.
    fn view(&self) -> Option<MultiView> {
        None
    }

    /// What a new session with two or more repositories chooses before its first send.
    fn choosing(&self) -> Option<MultiChoosing> {
        None
    }

    /// Chooses where the new session works (worktrees in each, or the folders).
    fn choose(&self, _: changes::domain::worktree::Where) {}

    /// Ticks or unticks bringing the first repository's uncommitted files along.
    fn toggle_bring(&self) {}

    /// Whether "+ Add a repository" is offered (the session's folder is known).
    fn can_add(&self) -> bool {
        false
    }

    /// Adds `folder` to the open session: listed until the first send in a new session, else
    /// given its own worktree on the session's branch (or edited in place) and reachable from
    /// the next turn. On failure the session is as it was.
    fn add(&self, _folder: PathBuf) -> Done<(), WorktreeError> {
        Box::pin(std::future::ready(Err(WorktreeError::Failed("This session can't work across repositories.".to_owned()))))
    }

    /// Takes repository `i` (from 1; the first stays) out of the session. Its worktree and
    /// branch stay; turns stop reaching it.
    fn take_out(&self, _i: usize) -> Done<(), WorktreeError> {
        Box::pin(std::future::ready(Ok(())))
    }

    /// The merge sheet; `None` when nothing can merge.
    fn merge_sheet(&self) -> Option<MultiMerge> {
        None
    }

    /// Merges the repositories named by `choice`, every one checked first.
    fn merge(&self, _ticked: Vec<String>, _choice: MergeChoice, _remove: bool) -> Done<MergedAll, WorktreeError> {
        Box::pin(std::future::ready(Err(WorktreeError::Failed("Nothing to merge.".to_owned()))))
    }

    /// Repository `i`'s folder (its worktree, or the folder itself).
    fn folder(&self, _i: usize) -> Option<PathBuf> {
        None
    }
}

/// The adapter for a chat with no repositories of its own: every default.
pub struct OneRepository;

impl Repositories for OneRepository {}
