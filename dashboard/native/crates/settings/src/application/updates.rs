//! What the About page needs from outside: asking for a newer Flashboard release and installing
//! it, and how big the history is. Both block (a request, a database); the screen calls them
//! on the background executor.

/// What a check found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Found {
    /// This is the newest release.
    Newest,
    /// A newer release exists.
    Newer {
        /// Its version, "0.6.0".
        version: String,
        /// Whether Flashboard can install it itself (its file and checksum are published).
        can_install: bool,
    },
}

/// What an install did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Installed {
    /// The version now on disk.
    pub version: String,
    /// Whether the running copy has to be restarted to use it.
    pub restart: bool,
}

/// An update that could not be checked or installed: GitHub was out of reach, or the download
/// did not match its checksum. The person is told one sentence for any of it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Failed;

/// Looking for a newer release and installing it.
pub trait Updates: Send + Sync {
    /// Asks whether a newer release exists. Blocks.
    fn check(&self) -> Result<Found, Failed>;

    /// Downloads the newest release, checks it against its checksum and puts it in place.
    /// Blocks. On failure nothing changes.
    fn install(&self) -> Result<Installed, Failed>;

    /// When the last check ended, in milliseconds, when one already did before the screen
    /// opened (the design's samples); a live run starts with none.
    fn checked(&self) -> Option<u64> {
        None
    }
}

/// How much the usage history holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HistorySize {
    /// The database's size in bytes.
    pub bytes: u64,
    /// The samples stored.
    pub samples: u64,
}

/// Reading the history's size.
pub trait Storage: Send + Sync {
    /// The history's size now; `None` when the service can't tell. Blocks.
    fn history(&self) -> Option<HistorySize>;
}
