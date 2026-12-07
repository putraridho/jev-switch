//! The settings file (DESIGN 7.4): private and written atomically. The same JSON file rules
//! (read whole, set an unreadable file aside, write privately and atomically) serve any
//! other preferences file the app keeps beside it, such as the chat's choices.

use crate::fsutil::write_private_atomic;
use jev_usage_core::port::{SettingsStore, StoreError};
use jev_usage_core::settings::Settings;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The value stored as JSON at `path`; `None` when the file is missing or cannot be read
/// as a `T`. An unreadable file is renamed to `<name>.invalid`, so the next save starts clean
/// and the old bytes are kept for a look.
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    let value = serde_json::from_slice::<T>(&bytes).ok();
    if value.is_none() {
        let mut invalid = path.as_os_str().to_os_string();
        invalid.push(".invalid");
        let _ = std::fs::rename(path, PathBuf::from(invalid));
    }
    value
}

/// Writes `value` as JSON to `path`, privately (0600) and atomically.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<(), StoreError> {
    let bytes = serde_json::to_vec(value).map_err(|_| StoreError::Unavailable)?;
    write_private_atomic(path, &bytes).map_err(|_| StoreError::Unavailable)
}

/// Settings as one JSON file. A missing or invalid file yields defaults.
#[derive(Debug)]
pub struct JsonSettingsStore {
    path: PathBuf,
}

impl JsonSettingsStore {
    /// A store for the file at `path`; nothing is read yet.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl SettingsStore for JsonSettingsStore {
    fn load(&self) -> Settings {
        load_json::<Settings>(&self.path).map_or_else(Settings::defaults, Settings::validated)
    }

    fn save(&self, s: &Settings) -> Result<(), StoreError> {
        save_json(&self.path, s)
    }
}
