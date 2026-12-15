//! Where drafts are kept: in memory for the run, and for saved sessions in a file beside the
//! app's settings so they survive a restart. (The Svelte app kept one draft in memory only.)

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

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

/// State shared between [`FileDrafts`] and its writer thread.
struct Pending {
    drafts: BTreeMap<String, String>,
    version: u64,
    written: u64,
    due: Option<Instant>,
    closing: bool,
}

/// Drafts of saved sessions in a JSON file, read once when it starts. Writes happen on one
/// lazily spawned background thread once typing settles, so a keystroke never waits for the
/// disk, and any pending change flushes when the store is dropped.
pub struct FileDrafts {
    path: PathBuf,
    settle: Duration,
    now: RefCell<Drafts>,
    state: Arc<(Mutex<Pending>, Condvar)>,
    writer: RefCell<Option<JoinHandle<()>>>,
}

impl FileDrafts {
    /// The drafts kept in `dir`, with what an earlier run left in them.
    pub fn in_dir(dir: &std::path::Path) -> Self {
        Self::in_dir_with_settle(dir, SETTLE)
    }

    fn in_dir_with_settle(dir: &std::path::Path, settle: Duration) -> Self {
        let path = dir.join(FILE_NAME);
        let stored: BTreeMap<String, String> = load_json(&path).unwrap_or_default();
        let mut drafts = Drafts::default();
        for (id, text) in &stored {
            if let Ok(id) = id.parse::<u64>() {
                drafts.keep(SessionId(id), text);
            }
        }
        let pending = Pending { drafts: stored, version: 0, written: 0, due: None, closing: false };
        Self {
            path,
            settle,
            now: RefCell::new(drafts),
            state: Arc::new((Mutex::new(pending), Condvar::new())),
            writer: RefCell::new(None),
        }
    }

    /// Starts the single background writer on the first saved-session change.
    fn ensure_writer(&self) {
        let mut writer = self.writer.borrow_mut();
        if writer.is_some() {
            return;
        }
        let path = self.path.clone();
        let state = Arc::clone(&self.state);
        if let Ok(handle) = std::thread::Builder::new()
            .name("flashboard-drafts".into())
            .spawn(move || write_loop(path, state))
        {
            *writer = Some(handle);
        }
    }

    #[cfg(test)]
    fn wait_written(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let Ok(mut pending) = self.state.0.lock() else { return false };
        while pending.written < pending.version {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else { return false };
            let Ok((guard, _)) = self.state.1.wait_timeout(pending, left) else { return false };
            pending = guard;
        }
        true
    }
}

/// Waits for typing to settle (or the store to close), then writes the latest snapshot.
fn write_loop(path: PathBuf, state: Arc<(Mutex<Pending>, Condvar)>) {
    let (lock, wake) = &*state;
    loop {
        let (target, snapshot) = {
            let Ok(mut pending) = lock.lock() else { return };
            loop {
                if pending.version == pending.written {
                    if pending.closing {
                        return;
                    }
                    let Ok(guard) = wake.wait(pending) else { return };
                    pending = guard;
                    continue;
                }
                let remaining = if pending.closing {
                    None
                } else {
                    pending.due.and_then(|due| due.checked_duration_since(Instant::now()))
                };
                if let Some(wait) = remaining.filter(|d| !d.is_zero()) {
                    let Ok((guard, _)) = wake.wait_timeout(pending, wait) else { return };
                    pending = guard;
                    continue;
                }
                break (pending.version, pending.drafts.clone());
            }
        };
        // A failed write keeps the old file; the draft stays in memory.
        let _ = save_json(&path, &snapshot);
        if let Ok(mut pending) = lock.lock() {
            pending.written = target;
            wake.notify_all();
        }
    }
}

impl Drop for FileDrafts {
    fn drop(&mut self) {
        if let Ok(mut pending) = self.state.0.lock() {
            pending.closing = true;
            self.state.1.notify_all();
        }
        if let Some(handle) = self.writer.get_mut().take() {
            let _ = handle.join();
        }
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
        if let Ok(mut pending) = self.state.0.lock() {
            match self.now.borrow().get(session) {
                Some(text) => pending.drafts.insert(session.0.to_string(), text.to_owned()),
                None => pending.drafts.remove(&session.0.to_string()),
            };
            pending.version += 1;
            pending.due = Some(Instant::now() + self.settle);
            self.state.1.notify_all();
        }
        self.ensure_writer();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    #[test]
    fn drafts_of_saved_sessions_survive_a_restart() {
        let dir = scratch_dir();
        let first = FileDrafts::in_dir(&dir);
        first.keep(SessionId(7), "half a thought");
        first.keep(SessionId(1 << 63 | 3), "unsaved chat");
        drop(first);
        let second = FileDrafts::in_dir(&dir);
        assert_eq!(second.load(SessionId(7)).as_deref(), Some("half a thought"));
        assert_eq!(second.load(SessionId(1 << 63 | 3)), None, "an unsaved chat has no identity next run");
        second.keep(SessionId(7), "");
        drop(second);
        assert_eq!(FileDrafts::in_dir(&dir).load(SessionId(7)), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settled_drafts_are_written_while_running() {
        let dir = scratch_dir();
        let store = FileDrafts::in_dir_with_settle(&dir, Duration::from_millis(10));
        store.keep(SessionId(7), "first");
        store.keep(SessionId(7), "second");
        assert!(store.wait_written(Duration::from_secs(10)), "background writer did not settle in time");
        assert_eq!(FileDrafts::in_dir(&dir).load(SessionId(7)).as_deref(), Some("second"));
        drop(store);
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
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("flashboard-drafts-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        dir
    }
}
