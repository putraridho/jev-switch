//! The chat's saved choices (mode, Orchestrate switch, model pin) as a JSON file beside the
//! settings file, under the same file rules (`jev_usage_io::settings_file`).

use jev_chat_core::choices::ChatChoices;
use jev_chat_io::settings::ChoicesStore;
use jev_usage_io::settings_file::{load_json, save_json};
use std::path::PathBuf;

/// The file's name in the app's folder.
pub const FILE_NAME: &str = "chat.json";

/// The chat's choices as one JSON file. A missing or invalid file yields defaults; a key
/// missing from an older file reads as its default.
#[derive(Debug)]
pub struct JsonChoicesStore {
    path: PathBuf,
}

impl JsonChoicesStore {
    /// A store for the file at `path`; nothing is read yet.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl ChoicesStore for JsonChoicesStore {
    fn load(&self) -> ChatChoices {
        load_json(&self.path).unwrap_or_default()
    }

    fn save(&self, choices: &ChatChoices) {
        // A failed save keeps the old file; the chat carries on with the choice made.
        let _ = save_json(&self.path, choices);
    }
}
