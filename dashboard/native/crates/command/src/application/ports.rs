//! What the keyboard model needs from outside: a place to keep the person's changes.

use crate::domain::keymap::Keymap;

/// What reading the person's keymap gave.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// The defaults with the person's changes on top.
    pub keymap: Keymap,
    /// What in the file could not be used (a key that does not read, a command that does
    /// not exist), one sentence each.
    pub problems: Vec<String>,
}

/// Where the keymap's changes live (`keymap.json`).
pub trait KeymapStore: Send + Sync {
    /// The keymap as the store has it now: the defaults when there is nothing stored or it
    /// cannot be read (the problems say why).
    fn load(&self) -> Loaded;

    /// Keeps `keymap`'s changes from the defaults. On failure nothing changes.
    fn save(&self, keymap: &Keymap) -> std::io::Result<()>;

    /// Where the stored changes can be edited by hand, making the file when there is none (with
    /// a header that says how it reads).
    fn editable(&self) -> std::io::Result<std::path::PathBuf>;

    /// A token that differs whenever the stored changes do (a file's modified time), cheap
    /// enough to ask every second.
    fn stamp(&self) -> Option<u128>;
}
