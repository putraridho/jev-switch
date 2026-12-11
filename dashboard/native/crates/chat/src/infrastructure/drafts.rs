//! Where drafts are kept: in memory for the run, and for saved sessions in a file beside the
//! app's settings so they survive a restart. (The Svelte app kept one draft in memory only.)

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jev_usage_io::settings_file::{load_json, save_json};

use crate::application::ports::DraftStore;
use crate::domain::drafts::Drafts;
use crate::domain::sessions::SessionId;

/// The file's name in the app's folder.
pub const FILE_NAME: &str = "flashboard-drafts.json";

/// How long after the last keystroke the file is written.
const SETTLE: Duration = Duration::from_millis(500);

/// Drafts kept for this run only (the samples, and a chat without an app folder).
#[derive(Default)]
pub struct MemoryDrafts(RefCell<Drafts>);

impl DraftStore for MemoryDrafts {
    fn load(&self, session: SessionId) -> Option<String> {
        self.0.borrow().get(session).map(str::to_owned)
    }

    fn keep(&self, session: SessionId, text: &str) {
        self.0.borrow_mut().keep(session, text);
    }
}

/// Whether `session` is saved on disk, so its identity means the same next run (a chat with
/// no saved session yet has one only for this run).
fn is_saved(session: SessionId) -> bool {
    session.0 >> 63 == 0
}

/// Drafts of saved sessions in a JSON file, read once when it starts. Writes happen on a
/// thread of their own once typing settles, so a keystroke never waits for the disk.
pub struct FileDrafts {
    path: PathBuf,
    now: RefCell<Drafts>,
    /// What the writer thread writes: the latest drafts of saved sessions.
    shared: Arc<Mutex<BTreeMap<String, String>>>,
    /// Counts the changes, so a write waits for typing to stop.
    changes: Arc<std::sync::atomic::AtomicU64>,
}

impl FileDrafts {
    /// The drafts kept in `dir`, with what an earlier run left in them.
    pub fn in_dir(dir: &std::path::Path) -> Self {
        let path = dir.join(FILE_NAME);
        let stored: BTreeMap<String, String> = load_json(&path).unwrap_or_default();
        let mut drafts = Drafts::default();
        for (id, text) in &stored {
            if let Ok(id) = id.parse::<u64>() {
                drafts.keep(SessionId(id), text);
            }
        }
        Self { path, now: RefCell::new(drafts), shared: Arc::new(Mutex::new(stored)), changes: Arc::default() }
    }

    /// Writes the saved sessions' drafts once typing has been quiet for [`SETTLE`].
    fn write_soon(&self) {
        use std::sync::atomic::Ordering;
        let mine = self.changes.fetch_add(1, Ordering::SeqCst) + 1;
        let (path, shared, changes) = (self.path.clone(), Arc::clone(&self.shared), Arc::clone(&self.changes));
        std::thread::spawn(move || {
            std::thread::sleep(SETTLE);
            if changes.load(Ordering::SeqCst) != mine {
                return;
            }
            let Ok(drafts) = shared.lock() else { return };
            // A failed write keeps the old file; the draft stays in memory.
            let _ = save_json(&path, &*drafts);
        });
    }
}

impl DraftStore for FileDrafts {
    fn load(&self, session: SessionId) -> Option<String> {
        self.now.borrow().get(session).map(str::to_owned)
    }

    fn keep(&self, session: SessionId, text: &str) {
        if !self.now.borrow_mut().keep(session, text) || !is_saved(session) {
            return;
        }
        if let Ok(mut shared) = self.shared.lock() {
            match self.now.borrow().get(session) {
                Some(text) => shared.insert(session.0.to_string(), text.to_owned()),
                None => shared.remove(&session.0.to_string()),
            };
        }
        self.write_soon();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_of_saved_sessions_survive_a_restart() {
        let dir = scratch_dir();
        let first = FileDrafts::in_dir(&dir);
        first.keep(SessionId(7), "half a thought");
        first.keep(SessionId(1 << 63 | 3), "unsaved chat");
        std::thread::sleep(SETTLE * 3);
        let second = FileDrafts::in_dir(&dir);
        assert_eq!(second.load(SessionId(7)).as_deref(), Some("half a thought"));
        assert_eq!(second.load(SessionId(1 << 63 | 3)), None, "an unsaved chat has no identity next run");
        second.keep(SessionId(7), "");
        std::thread::sleep(SETTLE * 3);
        assert_eq!(FileDrafts::in_dir(&dir).load(SessionId(7)), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn memory_drafts_forget_blank_text() {
        let store = MemoryDrafts::default();
        store.keep(SessionId(1), "hi");
        assert_eq!(store.load(SessionId(1)).as_deref(), Some("hi"));
        store.keep(SessionId(1), " ");
        assert_eq!(store.load(SessionId(1)), None);
    }

    /// A fresh scratch folder.
    fn scratch_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flashboard-drafts-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')', ' '], ""));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        dir
    }
}
