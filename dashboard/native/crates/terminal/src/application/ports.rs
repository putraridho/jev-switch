//! Starting a shell and talking to it.

use std::path::PathBuf;
use std::sync::Arc;

use crate::domain::screen::{Cell, Snapshot};

/// What to start.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Spawn {
    /// The program (the person's login shell).
    pub program: String,
    /// Its arguments.
    pub args: Vec<String>,
    /// The folder it opens in.
    pub folder: PathBuf,
    /// The grid's rows.
    pub rows: u16,
    /// The grid's columns.
    pub cols: u16,
}

/// Why no shell started.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SpawnError {
    /// The folder is gone (a removed worktree).
    FolderGone(PathBuf),
    /// Anything else, in words.
    Failed(String),
}

/// Called from the reader's thread when the screen changed or the process ended. It must be
/// cheap and must not block: the panel turns it into one repaint a frame.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Writes to a process and changes its size.
pub trait Drive: Send + Sync {
    /// Sends `bytes` to the process as typed.
    fn write(&self, bytes: &[u8]);

    /// The grid is now `rows` by `cols`.
    fn resize(&self, rows: u16, cols: u16);

    /// Ends the process. Nothing is left running.
    fn kill(&self);
}

/// What a process shows.
pub trait Display: Send + Sync {
    /// The screen now; the same one while nothing changed.
    fn snapshot(&self) -> Arc<Snapshot>;

    /// The program asked for the cursor keys to send application codes.
    fn app_cursor(&self) -> bool;

    /// The program asked for pastes to be bracketed.
    fn bracketed_paste(&self) -> bool;

    /// The text between two cells, in reading order.
    fn text(&self, from: Cell, to: Cell) -> String;

    /// The exit code once the process has ended.
    fn exit(&self) -> Option<i32>;
}

/// A running (or ended) process.
pub trait Process: Drive + Display {}

impl<T: Drive + Display> Process for T {}

/// Starts processes.
pub trait Spawner: Send + Sync {
    /// Starts `spec`; `wake` is called as it draws and when it ends.
    fn spawn(&self, spec: &Spawn, wake: Wake) -> Result<Arc<dyn Process>, SpawnError>;
}
