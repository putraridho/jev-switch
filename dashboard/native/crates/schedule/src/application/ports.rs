//! What the scheduler needs from outside: the saved tasks and runs, the clock, whether a folder
//! is there, and something that runs a task's prompt as a Chat session.

use chrono::NaiveDateTime;

use crate::domain::run::{Outcome, Run, RunId};
use crate::domain::task::Task;

/// The tasks and their runs, as saved.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Saved {
    /// Every task, in the order they were made.
    pub tasks: Vec<Task>,
    /// Their runs, oldest first.
    pub runs: Vec<Run>,
}

/// Where tasks and runs are kept between starts.
pub trait TaskStore {
    /// What was saved; empty the first time (or when nothing can be read).
    fn load(&self) -> Saved;

    /// Keeps `saved`. A failure loses only this save: the next one writes everything again.
    fn save(&self, saved: &Saved);
}

/// Local wall time.
pub trait Clock {
    /// Now, in your time zone.
    fn now(&self) -> NaiveDateTime;

    /// How long until local time `t` (zero when it has passed).
    fn until(&self, t: NaiveDateTime) -> std::time::Duration;
}

/// Whether a task's folder is there.
pub trait Folders {
    /// True when `folder` (as written, `~` allowed) is a folder on this machine.
    fn exists(&self, folder: &str) -> bool;
}

/// A run's progress, as the runner reports it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Progress {
    /// Where it is now.
    pub outcome: Outcome,
    /// The provider answering, once known.
    pub provider: Option<String>,
    /// The saved session, once its first turn is saved.
    pub session: Option<String>,
}

/// Where a runner sends progress. Called from any thread.
pub trait Report: Send + Sync {
    /// `run` moved on to `progress`.
    fn report(&self, run: RunId, progress: Progress);
}

/// Runs a task's prompt as a new Chat session in its own worktree.
pub trait Runner {
    /// Starts `task` as `run`, reporting through `report` until it ends. Returns at once.
    fn start(&self, run: RunId, task: &Task, report: std::sync::Arc<dyn Report>);

    /// Answers what `run` is waiting for: run it once (`allow`) or don't. False when that run
    /// waits for nothing (or is gone).
    fn decide(&self, run: RunId, allow: bool) -> bool;

    /// Whether `run` is still in this runner's hands. A run saved as going that the runner
    /// doesn't hold (its agent went when Flashboard quit) can't go on.
    fn holds(&self, run: RunId) -> bool;
}
