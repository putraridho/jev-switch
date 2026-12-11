//! Remembers the greeting in an empty marker file beside `keymap.json`.

use std::path::PathBuf;

use crate::application::welcome::Greeted;

/// The greeting's marker file.
pub struct GreetedFile {
    path: PathBuf,
}

impl GreetedFile {
    /// A marker at `path` (its folder is made when it is marked).
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl Greeted for GreetedFile {
    fn seen(&self) -> bool {
        self.path.exists()
    }

    fn mark(&self) {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder).ok();
        }
        std::fs::write(&self.path, b"").ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marked_once_it_stays_seen() {
        let path = std::env::temp_dir().join(format!("flashboard-greeted-{}", std::process::id())).join("keys-greeting");
        let greeted = GreetedFile::new(path.clone());
        assert!(!greeted.seen());
        greeted.mark();
        assert!(greeted.seen());
        std::fs::remove_dir_all(path.parent().expect("a folder")).ok();
    }
}
