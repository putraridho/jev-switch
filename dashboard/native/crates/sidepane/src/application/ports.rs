//! What the pane asks of the outside: a page in a browser, and the session's folder.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::domain::preview::{Console, Server, Width};
use crate::domain::tree::{Changed, Entry};

/// Called from a browser's thread when a new frame or state is ready. Cheap, never blocking:
/// the pane turns it into one repaint a frame.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// How a frame's bytes are encoded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Encoding {
    /// PNG.
    Png,
    /// JPEG (what a screencast sends).
    Jpeg,
}

/// One picture of the page, encoded as the browser sent it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Frame {
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
    /// How its bytes are encoded.
    pub encoding: Encoding,
    /// The encoded picture.
    pub bytes: Arc<Vec<u8>>,
    /// Counts up with each new frame, so the pane decodes a frame once.
    pub sequence: u64,
}

/// Why no page opened.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PageError {
    /// No browser is installed to draw it with.
    NoBrowser,
    /// Anything else, in words.
    Failed(String),
}

/// A page you and Claude use, one at a time. Input is in fractions of the page (0 to 1), so it
/// lands in the same place at any size the pane draws it.
pub trait Page: Send + Sync {
    /// Goes to `url`.
    fn go(&self, url: &str);

    /// Reloads.
    fn reload(&self);

    /// Back in its history.
    fn back(&self);

    /// Forward in its history.
    fn forward(&self);

    /// A click at (`x`, `y`).
    fn click(&self, x: f32, y: f32);

    /// A key typed while you drive: `key` is its DOM name ("Enter", "ArrowDown", "a") and
    /// `text` what it types, if anything.
    fn key(&self, key: &str, text: Option<&str>);

    /// The wheel turned by `dy` CSS pixels over (`x`, `y`).
    fn scroll(&self, x: f32, y: f32, dy: f32);

    /// Draws the page at `width`; with [`Width::Fit`], at `fit` CSS pixels wide and tall.
    fn resize(&self, width: Width, fit: (u32, u32));

    /// The address it shows now.
    fn url(&self) -> String;

    /// The latest picture, the same one while nothing changed; `None` before the first.
    fn frame(&self) -> Option<Arc<Frame>>;

    /// The dev server's state, as the page last saw it.
    fn server(&self) -> Server;

    /// The errors and requests the page logged since it opened.
    fn console(&self) -> Console;

    /// Stops sending frames (the pane is hidden or the app is) or starts again. Nothing is
    /// drawn while stopped.
    fn set_watching(&self, watching: bool);

    /// Ends the browser. Nothing is left running.
    fn close(&self);
}

/// Opens pages: one browser per session, started on first use.
pub trait Browser: Send + Sync {
    /// Opens `url`; `wake` is called as frames come.
    fn open(&self, url: &str, wake: Wake) -> Result<Arc<dyn Page>, PageError>;
}

/// A file as read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Loaded {
    /// Its size in bytes.
    pub bytes: u64,
    /// Its text, when its bytes read as text (`None` for a binary). Past the editor's limits
    /// only the start is read.
    pub text: Option<String>,
    /// How many lines it has, when it is text.
    pub lines: usize,
    /// Whether the system would run it as a program (the executable bit).
    pub executable: bool,
}

/// Why the folder refused.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FolderError {
    /// The file or folder is gone.
    Gone,
    /// Anything else, in words.
    Failed(String),
}

/// What is in the session's folder and what changed in it.
pub trait Listing: Send + Sync {
    /// The folder's name, as the tree's heading shows it.
    fn name(&self) -> String;

    /// Whether the folder is the session's worktree.
    fn is_worktree(&self) -> bool;

    /// Every file and folder in it that git doesn't ignore, by path from its root.
    fn entries(&self) -> Result<Vec<Entry>, FolderError>;

    /// The files changed in this session, with their line counts.
    fn changed(&self) -> Vec<Changed>;

    /// The lines (from 0) of `path` that changed in this session.
    fn changed_lines(&self, path: &str) -> BTreeSet<usize>;

    /// A number that changes whenever anything in the folder does (cheap to ask often).
    fn stamp(&self) -> u64;
}

/// Reading and writing the session's files.
pub trait Files: Send + Sync {
    /// Reads `path`.
    fn read(&self, path: &str) -> Result<Loaded, FolderError>;

    /// Writes `text` to `path`. On failure the file is as it was.
    fn write(&self, path: &str, text: &str) -> Result<(), FolderError>;
}

/// The session's folder: its listing and its files.
pub trait Folder: Listing + Files {}

impl<T: Listing + Files> Folder for T {}
