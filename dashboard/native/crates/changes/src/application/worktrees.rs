//! What a session's own worktree needs from outside: making it, merging it back, removing it.
//! Unlike the review ports these change the repository, so each says what it leaves behind
//! when it fails: nothing changed (both folders as they were), except where a method says
//! otherwise.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::domain::worktree::{Behind, MergeChoice};

/// Why a worktree action did not happen. The folders are as they were.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorktreeError {
    /// The folder is no git repository: sessions there work in the folder.
    NotARepository,
    /// There is no `git` program.
    GitMissing,
    /// The worktree holds work that is not committed, and removing it would lose it.
    Uncommitted,
    /// Your folder is not in a state the merge can start from (a merge or rebase is open, or it
    /// is on another branch than the base).
    FolderBusy(String),
    /// The merge or the apply found a conflict.
    Conflict(String),
    /// Anything else git said.
    Failed(String),
}

impl fmt::Display for WorktreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotARepository => f.write_str("This folder is not a git repository, so it cannot have worktrees."),
            Self::GitMissing => f.write_str("git is not installed."),
            Self::Uncommitted => f.write_str("The worktree has work that is not committed. Commit it or merge first; nothing was removed."),
            Self::FolderBusy(why) | Self::Conflict(why) | Self::Failed(why) => f.write_str(why),
        }
    }
}

/// A worktree just made.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Created {
    /// Its folder.
    pub path: PathBuf,
    /// Its branch.
    pub branch: String,
    /// The branch it started from.
    pub base: String,
    /// The commit it started at, short.
    pub sha: String,
    /// What to tell the person when dependencies could not be linked.
    pub note: Option<String>,
}

/// Where a merge ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Merged {
    /// The base has the work (a merge, or the changes as uncommitted files).
    Landed {
        /// Whether the worktree was removed after.
        removed: bool,
    },
    /// The branch was pushed; this is where to open the pull request.
    Pushed {
        /// The compare page, when the remote is one that has them.
        url: Option<String>,
    },
}

/// Worktrees of a repository.
pub trait Worktrees: Send + Sync {
    /// Whether `branch` exists in the repository `repo` (for naming a new one).
    fn branch_exists(&self, repo: &Path, branch: &str) -> bool;

    /// Makes a worktree for `branch` under `root`, from the folder's current branch at its
    /// head, linking installed dependencies from the folder. With `bring`, the folder's
    /// uncommitted files come along (they stay in the folder too).
    fn create(&self, repo: &Path, branch: &str, path: &Path, bring: bool) -> Result<Created, WorktreeError>;

    /// Whether the base moved on since the worktree's branch started, and a file both changed.
    fn behind(&self, worktree: &Path) -> Option<Behind>;

    /// Merges the worktree's work back by `choice`; with `remove`, removes the worktree after.
    /// On failure both folders are as they were.
    fn merge(&self, worktree: &Path, choice: MergeChoice, remove: bool) -> Result<Merged, WorktreeError>;

    /// Removes the worktree's folder. Never the branch; refuses ([`WorktreeError::Uncommitted`])
    /// when work in it is not committed.
    fn remove(&self, worktree: &Path) -> Result<(), WorktreeError>;
}

/// Makes a new session's own worktree in the repository whose top is `repo`: a branch named
/// after `title` (`domain::worktree::branch_name`, with a number added when the name is
/// taken) in its folder under `root`.
pub fn new_session_worktree(worktrees: &dyn Worktrees, repo: &Path, title: &str, root: &Path, bring: bool) -> Result<Created, WorktreeError> {
    let branch = crate::domain::worktree::branch_name(crate::domain::worktree::PREFIX, title, |name| worktrees.branch_exists(repo, name));
    new_worktree(worktrees, repo, &branch, root, bring)
}

/// Makes a worktree on the new branch `branch` in the repository whose top is `repo`, in its
/// folder under `root`. A session's worktree and a scheduled run's both start here.
pub fn new_worktree(worktrees: &dyn Worktrees, repo: &Path, branch: &str, root: &Path, bring: bool) -> Result<Created, WorktreeError> {
    let path = crate::domain::worktree::worktree_path(root, repo, branch);
    worktrees.create(repo, branch, &path, bring)
}
