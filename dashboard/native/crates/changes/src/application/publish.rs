//! What publishing a branch needs from outside: git to commit and push, GitHub (the `gh`
//! program) for the pull request and its checks, and something to draft the words. A push or
//! a merge changes the world, so each one is asked for by name and none runs on its own.

use std::path::Path;
use std::sync::Arc;

use super::ports::{GitError, History};
use crate::domain::pull::{Check, CommitDraft, CommitFile, Fix, PrDraft, PullRequest, Standing};

/// Why GitHub could not do what was asked, in words.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HubError(pub String);

/// Commits and pushes: the one place Flashboard changes a repository.
pub trait Publish: Send + Sync {
    /// The files a commit could take: staged ones and not staged ones, new files included, all
    /// ticked to begin with.
    fn files(&self, folder: &Path) -> Result<Vec<CommitFile>, GitError>;

    /// Commits `paths` with `message` (they are staged for it) and nothing else. On failure
    /// nothing is committed.
    fn commit(&self, folder: &Path, message: &str, paths: &[String]) -> Result<(), GitError>;

    /// Pushes the branch to its upstream, setting one when it has none. On failure the remote
    /// is as it was.
    fn push(&self, folder: &Path) -> Result<(), GitError>;
}

/// GitHub, through `gh` in the session's folder.
pub trait Hub: Send + Sync {
    /// Whether GitHub can be asked, and the pull request and checks of `branch` when it can.
    fn standing(&self, folder: &Path, branch: &str) -> Standing;

    /// The failing part of a check's log, only that.
    fn failing_output(&self, folder: &Path, check: &Check) -> Result<String, HubError>;

    /// Opens a pull request, a draft when `as_draft`; the new request.
    fn create(&self, folder: &Path, draft: &PrDraft, as_draft: bool) -> Result<PullRequest, HubError>;

    /// Merges the pull request. On failure it stays open.
    fn merge(&self, folder: &Path, number: u32) -> Result<(), HubError>;
}

/// Drafts the words of a commit and of a pull request.
pub trait Drafter: Send + Sync {
    /// A commit message for `files`.
    fn commit(&self, folder: &Path, files: &[CommitFile]) -> CommitDraft;

    /// A pull request for the branch with `history`, over `files` files.
    fn pull_request(&self, history: &History, files: usize) -> PrDraft;
}

/// What is already open when the block starts: a design frame's state.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Opened {
    /// Nothing.
    #[default]
    Nothing,
    /// The commit card.
    Commit,
    /// The Create PR card.
    Pr,
    /// The merge dialog.
    Merge,
}

/// The three ports together.
#[derive(Clone)]
pub struct PublishPorts {
    /// Commit and push.
    pub publish: Arc<dyn Publish>,
    /// GitHub.
    pub hub: Arc<dyn Hub>,
    /// The words.
    pub drafts: Arc<dyn Drafter>,
    /// Where "Fix failing check" stands when the block opens (a try may already run).
    pub fix: Fix,
    /// What is open from the start.
    pub opened: Opened,
}

impl PublishPorts {
    /// The ports of a real folder: `git`, `gh`, and drafts from the file and commit names.
    pub fn new(publish: Arc<dyn Publish>, hub: Arc<dyn Hub>, drafts: Arc<dyn Drafter>) -> Self {
        Self { publish, hub, drafts, fix: Fix::default(), opened: Opened::Nothing }
    }
}
