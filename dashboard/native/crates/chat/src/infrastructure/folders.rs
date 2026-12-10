//! The folder picker's disk: lists the folders inside a folder. Run it off the UI thread.

use std::io::ErrorKind;
use std::path::Path;

use crate::domain::sessions::{FolderError, FolderLister};

/// Lists folders on the local disk.
#[derive(Clone, Copy, Debug, Default)]
pub struct DiskFolders;

impl FolderLister for DiskFolders {
    fn list(&self, path: &Path) -> Result<Vec<String>, FolderError> {
        let entries = std::fs::read_dir(path).map_err(|e| match e.kind() {
            ErrorKind::NotFound => FolderError::NotFound,
            _ => FolderError::Unreadable,
        })?;
        // A folder that cannot be read halfway returns nothing, as the port promises.
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|_| FolderError::Unreadable)?;
            if entry.file_type().map_err(|_| FolderError::Unreadable)?.is_dir() {
                names.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_folders_only_and_says_when_one_is_missing() {
        let dir = std::env::temp_dir().join(format!("chat-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("inside")).expect("a scratch folder");
        std::fs::write(dir.join("file.txt"), "x").expect("a scratch file");
        assert_eq!(DiskFolders.list(&dir), Ok(vec!["inside".to_owned()]));
        assert_eq!(DiskFolders.list(&dir.join("nope")), Err(FolderError::NotFound));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
