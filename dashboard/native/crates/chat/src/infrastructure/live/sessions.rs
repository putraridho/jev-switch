//! Sessions in the live adapter: the identity Chat gives a saved session or an open chat, and
//! the history's entries as the sessions list shows them.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use jev_chat_core::ipc::ChatHistoryEntry;
use jev_usage_core::text::{provider_name, LocalTime};

use super::clock;
use crate::domain::sessions::{Session, SessionId};

/// Set on the identity of a chat that has no saved session yet.
const UNSAVED: u64 = 1 << 63;

/// The identity of the session saved at `path`: stable across runs (FNV-1a), below the
/// unsaved chats' range.
pub fn id_of_path(path: &str) -> SessionId {
    let hash = path.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    SessionId(hash & !UNSAVED)
}

/// The identity of open chat `chat_id` while it has no saved session.
pub fn id_of_chat(chat_id: u32) -> SessionId {
    SessionId(UNSAVED | u64::from(chat_id))
}

/// The last part of a path ("jev-switch" for "/home/r/src/jev-switch").
pub fn last_part(path: &str) -> &str {
    Path::new(path.trim_end_matches('/')).file_name().and_then(|name| name.to_str()).unwrap_or(path)
}

/// One saved session as the list shows it.
pub fn session(entry: &ChatHistoryEntry, local: &dyn LocalTime) -> Session {
    Session {
        id: id_of_path(&entry.path),
        title: Some(Arc::from(entry.title.as_str())),
        first_message: Arc::from(entry.title.as_str()),
        providers: entry.providers.iter().map(|p| Arc::from(provider_name(*p))).collect(),
        folder: Arc::from(last_part(&entry.project)),
        last_active: clock::day(clock::at_millis(local, entry.saved_ms)),
        pinned: entry.pinned,
        archived: entry.archived,
        from_terminal: false,
        tags: entry.tags.iter().map(|tag| Arc::from(tag.as_str())).collect(),
    }
}

/// Which saved session each identity in the list stands for.
#[derive(Clone, Debug, Default)]
pub struct Paths(HashMap<SessionId, String>);

impl Paths {
    /// The paths of `entries`.
    pub fn of(entries: &[ChatHistoryEntry]) -> Self {
        Self(entries.iter().map(|entry| (id_of_path(&entry.path), entry.path.clone())).collect())
    }

    /// The saved session `id` stands for, if the list holds it.
    pub fn get(&self, id: SessionId) -> Option<&str> {
        self.0.get(&id).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use jev_usage_core::provider::ProviderKey;
    use jev_usage_core::text::LocalStamp;
    use jev_usage_core::time::UnixSeconds;

    use super::*;

    struct Utc;

    impl LocalTime for Utc {
        fn local(&self, _: UnixSeconds) -> LocalStamp {
            LocalStamp { year: 2026, month: 12, day: 10, weekday: 3, hour: 9, minute: 5 }
        }
    }

    fn entry(path: &str) -> ChatHistoryEntry {
        ChatHistoryEntry {
            path: path.into(),
            project: "/home/r/src/jev-switch/".into(),
            title: "Fix the flaky test".into(),
            saved_ms: 1,
            turns: 2,
            providers: vec![ProviderKey::Claude, ProviderKey::Codex],
            pinned: true,
            tags: Vec::new(),
            archived: false,
            current: false,
        }
    }

    #[test]
    fn a_saved_session_keeps_its_identity_and_an_unsaved_chat_has_its_own() {
        assert_eq!(id_of_path("/s/a.json"), id_of_path("/s/a.json"));
        assert_ne!(id_of_path("/s/a.json"), id_of_path("/s/b.json"));
        assert_ne!(id_of_path("/s/a.json"), id_of_chat(0));
        assert_ne!(id_of_chat(1), id_of_chat(2));
    }

    #[test]
    fn an_entry_reads_as_a_row() {
        let row = session(&entry("/s/a.json"), &Utc);
        assert_eq!(row.id, id_of_path("/s/a.json"));
        assert_eq!(row.display_title(), "Fix the flaky test");
        assert_eq!(&*row.folder, "jev-switch");
        assert_eq!(row.providers.iter().map(|p| &**p).collect::<Vec<_>>(), ["Claude", "Codex"]);
        assert!(row.pinned);
        assert_eq!(Paths::of(&[entry("/s/a.json")]).get(row.id), Some("/s/a.json"));
        assert_eq!(Paths::of(&[]).get(row.id), None);
    }
}
