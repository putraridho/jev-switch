//! What reviewing a branch needs from outside: git, a clock, and somewhere to keep the
//! viewed marks. Every one is read-only toward the repository.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::domain::branch::Branch;
use crate::domain::changes::ChangeSet;
use crate::domain::commit::Commit;
use crate::domain::scope::Scope;
use crate::domain::viewed::Viewed;

/// Why git could not answer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GitError {
    /// The folder is no repository.
    NotARepository,
    /// There is no `git` program to run.
    Missing,
    /// Anything else, in words ("git is not installed").
    Failed(String),
}

/// A branch with its commits over the base, newest first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct History {
    /// The branch.
    pub branch: Branch,
    /// Its commits over the base.
    pub commits: Vec<Commit>,
}

/// The branch's state, cheaply: what the Branch block and the peek link show.
pub trait ReadBranch: Send + Sync {
    /// The branch `folder` is on, against its base. Never changes the repository (no index
    /// lock, no fetch).
    fn branch(&self, folder: &Path) -> Result<Branch, GitError>;

    /// A number that changes when the repository's index, head or branch moved, read without
    /// starting git. The same number means the last [`ReadBranch::branch`] still holds.
    fn signature(&self, folder: &Path) -> u64;
}

/// The branch's commits and diffs.
pub trait ReadChanges: Send + Sync {
    /// The branch and its commits over the base.
    fn history(&self, folder: &Path) -> Result<History, GitError>;

    /// The files `scope` changed. A diff past what the sheet keeps comes back with `cut` set.
    fn changes(&self, folder: &Path, scope: &Scope) -> Result<ChangeSet, GitError>;

    /// Where to open a pull request for the branch, if its remote is one the sheet knows.
    fn compare_url(&self, folder: &Path) -> Option<String>;
}

/// Everything the Changes views need of git.
pub trait Git: ReadBranch + ReadChanges {}

impl<T: ReadBranch + ReadChanges> Git for T {}

/// The time, in seconds since 1970.
pub trait Clock: Send + Sync {
    /// Now.
    fn now(&self) -> i64;
}

/// Who the review belongs to, for the sheet's subtitle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionLabel {
    /// The session's title ("Speed up jev-code with advanced Rust").
    pub title: String,
    /// The provider answering it ("Claude").
    pub provider: String,
}

/// What the views take: git, the folder, the session, the clock and the marks.
#[derive(Clone)]
pub struct ChangesPorts {
    /// Git.
    pub git: Arc<dyn Git>,
    /// The session's working folder.
    pub folder: PathBuf,
    /// The session.
    pub session: SessionLabel,
    /// The time.
    pub clock: Arc<dyn Clock>,
    /// The viewed marks, kept for the session as long as the app runs.
    pub marks: Arc<Mutex<Viewed>>,
    /// Commit, push and the pull request, when the Branch block may offer them.
    pub publish: Option<super::publish::PublishPorts>,
}

impl ChangesPorts {
    /// Ports over `git` for `folder`, with no marks yet.
    pub fn new(git: Arc<dyn Git>, folder: PathBuf, session: SessionLabel, clock: Arc<dyn Clock>) -> Self {
        Self { git, folder, session, clock, marks: Arc::new(Mutex::new(Viewed::default())), publish: None }
    }

    /// The same ports with the Branch block's commit, push and pull request actions.
    pub fn with_publish(mut self, publish: super::publish::PublishPorts) -> Self {
        self.publish = Some(publish);
        self
    }

    /// The folder as the rail writes it: the home folder as `~`.
    pub fn shown_folder(&self) -> String {
        let folder = self.folder.to_string_lossy();
        match std::env::var("HOME") {
            Ok(home) if !home.is_empty() && folder.starts_with(&home) => format!("~{}", &folder[home.len()..]),
            _ => folder.into_owned(),
        }
    }

    /// The folder's own name ("jev-switch").
    pub fn folder_name(&self) -> String {
        self.folder.file_name().map_or_else(|| self.folder.to_string_lossy().into_owned(), |name| name.to_string_lossy().into_owned())
    }
}
