//! The paired phones in `phones.json` in the app's folder: names and token hashes only, the
//! file readable by its owner alone, replaced whole through a temporary file.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::application::ports::PhoneStore;
use crate::domain::phones::{Phone, PhoneId};
use crate::domain::secret::TokenHash;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct File {
    v: u32,
    phones: Vec<Stored>,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    id: u64,
    name: String,
    hash: String,
    paired_ms: u64,
    #[serde(default)]
    answered_ms: Option<u64>,
}

/// `phones.json` in a folder.
pub struct JsonStore {
    path: PathBuf,
}

impl JsonStore {
    /// The file in `dir`.
    pub fn in_dir(dir: &std::path::Path) -> Self {
        Self { path: dir.join("phones.json") }
    }
}

impl PhoneStore for JsonStore {
    fn load(&self) -> Vec<Phone> {
        let Ok(text) = fs::read_to_string(&self.path) else {
            return Vec::new();
        };
        let Ok(file) = serde_json::from_str::<File>(&text) else {
            return Vec::new();
        };
        if file.v != VERSION {
            return Vec::new();
        }
        file.phones
            .into_iter()
            .filter_map(|s| Some(Phone { id: PhoneId(s.id), name: s.name, hash: TokenHash::from_hex(&s.hash)?, paired_ms: s.paired_ms, answered_ms: s.answered_ms }))
            .collect()
    }

    fn save(&self, phones: &[Phone]) -> std::io::Result<()> {
        let file = File {
            v: VERSION,
            phones: phones.iter().map(|p| Stored { id: p.id.0, name: p.name.clone(), hash: p.hash.hex(), paired_ms: p.paired_ms, answered_ms: p.answered_ms }).collect(),
        };
        let text = serde_json::to_string_pretty(&file).map_err(std::io::Error::other)?;
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let temp = self.path.with_extension("json.tmp");
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut out = options.open(&temp)?;
        out.write_all(text.as_bytes())?;
        out.sync_all()?;
        drop(out);
        fs::rename(&temp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_round_trip_and_only_the_hash_is_written() {
        let dir = std::env::temp_dir().join(format!("flashboard-phones-{}", std::process::id()));
        let store = JsonStore::in_dir(&dir);
        assert!(store.load().is_empty());
        let phone = Phone { id: PhoneId(3), name: "iPhone · Safari".into(), hash: TokenHash::of("secret-token"), paired_ms: 5, answered_ms: Some(9) };
        store.save(std::slice::from_ref(&phone)).unwrap();
        assert_eq!(store.load(), [phone]);
        let text = fs::read_to_string(dir.join("phones.json")).unwrap();
        assert!(!text.contains("secret-token"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(dir.join("phones.json")).unwrap().permissions().mode() & 0o777, 0o600);
        }
        fs::remove_dir_all(dir).ok();
    }
}
