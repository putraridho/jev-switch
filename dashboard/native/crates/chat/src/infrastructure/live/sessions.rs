//! Sessions in the live adapter: the identity Chat gives a saved session or an open chat, and
//! the history's entries as the sessions list shows them.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use jev_chat_core::ipc::{ChatHistoryEntry, ChatRole, ChatSessionState};
use jev_usage_core::text::{provider_name, LocalTime};

use super::clock;
use crate::domain::sessions::{Activity, Day, Session, SessionId};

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

/// The open chat an identity stands for, when it is one with no saved session yet.
pub fn chat_of(id: SessionId) -> Option<u32> {
    (id.0 & UNSAVED != 0).then(|| u32::try_from(id.0 & !UNSAVED).ok()).flatten()
}

/// The identity of the session open in `chat_id`, saved at `path` or not yet.
fn id_of(chat_id: u32, path: Option<&str>) -> SessionId {
    path.map_or_else(|| id_of_chat(chat_id), id_of_path)
}

/// What the open chats are doing ([`Activity`]), and a row for each one that has something
/// in it but no saved session yet (its first turn still runs), so a new session is listed at
/// once. `today` dates those rows.
pub fn open_chats(state: &ChatSessionState, today: Day) -> (Vec<Session>, Vec<(SessionId, Activity)>) {
    let mut unsaved = Vec::new();
    let mut activity = Vec::new();
    let front = id_of(state.chat_id, state.session_path.as_deref());
    if state.pending_permission.is_some() || state.pending_elicitation.is_some() {
        activity.push((front, Activity::Waiting));
    } else if state.busy {
        activity.push((front, Activity::Working));
    }
    let first = state.messages.iter().find(|m| m.role == ChatRole::User).map(|m| m.content.as_str());
    if let (None, Some(first)) = (&state.session_path, first) {
        unsaved.push(unsaved_row(front, state.title.as_deref(), first, &state.workspace, today));
    }
    for chat in &state.background {
        let id = id_of(chat.chat_id, chat.session_path.as_deref());
        activity.push((id, if chat.waiting { Activity::Waiting } else if chat.busy { Activity::Working } else { Activity::Finished }));
        if chat.session_path.is_none() {
            unsaved.push(unsaved_row(id, None, &chat.title, &chat.workspace, today));
        }
    }
    (unsaved, activity)
}

fn unsaved_row(id: SessionId, title: Option<&str>, first: &str, workspace: &str, today: Day) -> Session {
    Session {
        id,
        title: title.map(Arc::from),
        first_message: Arc::from(first.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim()),
        providers: Vec::new(),
        folder: Arc::from(last_part(workspace)),
        last_active: today,
        pinned: false,
        archived: false,
        from_terminal: false,
        tags: Vec::new(),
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
    use jev_chat_core::ipc::{ChatBackgroundSession, ChatMessage};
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

    fn behind(chat_id: u32, saved: Option<&str>, busy: bool, waiting: bool) -> ChatBackgroundSession {
        ChatBackgroundSession {
            chat_id,
            title: "Port the gateway".into(),
            session_path: saved.map(String::from),
            workspace: "/home/r/src/jev-switch".into(),
            busy,
            waiting,
            tools: Vec::new(),
            said: String::new(),
            route: None,
            pending_permission: None,
        }
    }

    #[test]
    fn a_new_chat_is_listed_before_it_is_saved_and_says_what_each_chat_does() {
        let today: Day = 20_000;
        let mut state = ChatSessionState::fresh("/home/r/src/jev-switch".into(), Vec::new(), Default::default());
        let (rows, activity) = open_chats(&state, today);
        assert!(rows.is_empty() && activity.is_empty(), "an empty chat is no session yet");

        state.chat_id = 3;
        state.busy = true;
        state.messages.push(ChatMessage { content: "\nFix the flaky test\nin chat-io".into(), ..user() });
        state.background = vec![behind(1, Some("/s/a.json"), false, true), behind(2, None, true, false), behind(4, Some("/s/b.json"), false, false)];
        let (rows, activity) = open_chats(&state, today);
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), [id_of_chat(3), id_of_chat(2)]);
        assert_eq!(&*rows[0].first_message, "Fix the flaky test");
        assert_eq!(&*rows[0].folder, "jev-switch");
        assert_eq!(rows[0].last_active, today);
        assert_eq!(chat_of(rows[1].id), Some(2));
        assert_eq!(chat_of(id_of_path("/s/a.json")), None);
        assert_eq!(
            activity,
            [
                (id_of_chat(3), Activity::Working),
                (id_of_path("/s/a.json"), Activity::Waiting),
                (id_of_chat(2), Activity::Working),
                (id_of_path("/s/b.json"), Activity::Finished),
            ]
        );
    }

    fn user() -> ChatMessage {
        ChatMessage {
            id: 1,
            role: ChatRole::User,
            content: String::new(),
            provider: None,
            model: None,
            route_reason: None,
            tool_calls: Vec::new(),
            thinking: None,
            changed_files: Vec::new(),
            status: jev_chat_core::ipc::ChatTurnStatus::Answered,
            usage: None,
            attachments: Vec::new(),
            at_ms: None,
            took_ms: None,
        }
    }
}
