//! Where the chat's mode, Orchestrate switch and pin are kept between runs: the same
//! `chat.json` the Tauri app writes beside its settings, so both apps start from the same
//! choices.

use std::path::PathBuf;

use jev_chat_core::choices::ChatChoices;
use jev_chat_io::settings::ChoicesStore;
use jev_usage_io::settings_file::{load_json, save_json};

/// The file's name in the app's folder.
pub const FILE_NAME: &str = "chat.json";

/// The chat's choices as one JSON file. A missing or invalid file yields the defaults.
#[derive(Debug)]
pub struct JsonChoices {
    path: PathBuf,
}

impl JsonChoices {
    /// The choices kept in `dir`'s `chat.json`; nothing is read yet.
    pub fn in_dir(dir: &std::path::Path) -> Self {
        Self { path: dir.join(FILE_NAME) }
    }
}

impl ChoicesStore for JsonChoices {
    fn load(&self) -> ChatChoices {
        load_json(&self.path).unwrap_or_default()
    }

    fn save(&self, choices: &ChatChoices) {
        // A failed save keeps the old file; the chat carries on with the choice made.
        let _ = save_json(&self.path, choices);
    }
}
