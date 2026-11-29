//! The desktop app's chat history: every saved session of every folder (the same files the
//! terminal's `/resume` and `/sessions` read), and the turns of the one an [`Engine`] has
//! resumed. Built on the session library so the two never disagree about what is saved.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use jev_session::application::session_library::scan_all;
use jev_session::infrastructure::session_file::FileSessions;
use jev_shared::infrastructure::jsonl_log as log;
use jev_shared::ProviderId;

use crate::application::engine::Engine;

/// A session file written this recently by someone else may still be open in a terminal.
const LIVE_WINDOW: Duration = Duration::from_secs(10 * 60);

/// One saved session, as the history list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedChat {
    /// The session file: what [`Engine::resume_from`] takes.
    pub path: PathBuf,
    /// The folder it ran in.
    pub project: PathBuf,
    /// Its name, else what was first asked.
    pub title: String,
    /// When it was last saved (ms since the epoch).
    pub saved_ms: u64,
    /// Logged turns.
    pub turns: usize,
    /// Providers that ran a turn, in the order they first appeared.
    pub providers: Vec<ProviderId>,
    /// Pinned with `/sessions pin`.
    pub pinned: bool,
}

/// One logged turn of a resumed session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedTurn {
    pub prompt: String,
    pub provider: ProviderId,
    pub model: String,
    /// The reply as saved (long replies are kept shortened).
    pub reply: String,
    /// Tool summaries, in order.
    pub tools: Vec<String>,
    /// Whether the turn was answered.
    pub ok: bool,
}

/// Every saved session in the default state folder, newest first; archived ones left out.
pub fn saved_chats() -> Vec<SavedChat> {
    log::state_dir().map_or_else(Vec::new, |state| saved_chats_in(&state))
}

/// [`saved_chats`] for `state_dir`.
pub fn saved_chats_in(state_dir: &Path) -> Vec<SavedChat> {
    scan_all(&FileSessions, state_dir)
        .into_iter()
        .filter(|e| !e.meta.archived)
        .map(|e| SavedChat {
            title: e.title(),
            project: PathBuf::from(&e.saved.project),
            saved_ms: e.saved.saved_ms,
            turns: e.saved.sessions.turns(),
            providers: e.saved.sessions.providers_used(),
            pinned: e.meta.pinned,
            path: e.path,
        })
        .collect()
}

/// The turns of the session `engine` holds, oldest first.
pub fn saved_turns(engine: &Engine) -> Vec<SavedTurn> {
    engine
        .sessions
        .log()
        .iter()
        .map(|r| SavedTurn {
            prompt: r.prompt.clone(),
            provider: r.provider,
            model: r.model.clone(),
            reply: r.reply.clone(),
            tools: r.tools.clone(),
            ok: r.ok,
        })
        .collect()
}

/// Names the session `engine` holds (shown in every history list) and saves it.
pub fn name_session(engine: &mut Engine, name: &str) {
    engine.sessions.set_name(Some(name));
    let _ = engine.save_now();
}

/// Whether the session file at `path` was written within the last few minutes, so a
/// terminal may still have it open. `now` is passed in for tests.
pub fn recently_written(path: &Path, now: SystemTime) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| now.duration_since(at).ok())
        .is_some_and(|age| age < LIVE_WINDOW)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jev_session::domain::saved_session::SavedSession;
    use jev_session::domain::session::Sessions;
    use jev_session::domain::turn_record::TurnRecord;
    use jev_session::infrastructure::saved_session_wire::render;
    use jev_session::infrastructure::session_file::{new_session_file, project_key};

    fn save(state: &Path, project: &Path, prompt: &str, saved_ms: u64) -> PathBuf {
        let mut sessions = Sessions::new();
        sessions.record(TurnRecord {
            prompt: prompt.into(),
            provider: ProviderId::Claude,
            model: "claude-sonnet-5-5".into(),
            reply: "done".into(),
            tools: vec!["Bash git status".into()],
            ok: true,
        });
        let saved = SavedSession { project: project_key(project), saved_ms, sessions, current: None };
        let path = new_session_file(state, project, saved_ms);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, render(&saved)).unwrap();
        path
    }

    #[test]
    fn every_folder_s_sessions_are_listed_newest_first() {
        let state = jev_testkit::temp_folder::Dir::new();
        let (a, b) = (jev_testkit::temp_folder::Dir::new(), jev_testkit::temp_folder::Dir::new());
        // Older than the 14 days /resume offers: the history still lists it.
        save(state.path(), a.path(), "Old question", 1_000);
        let newer = save(state.path(), b.path(), "Fix the flaky test", 2_000_000_000_000);
        let chats = saved_chats_in(state.path());
        assert_eq!(chats.len(), 2);
        assert_eq!(chats[0].title, "Fix the flaky test");
        assert_eq!(chats[0].path, newer);
        assert_eq!(chats[0].project, PathBuf::from(project_key(b.path())));
        assert_eq!(chats[0].providers, vec![ProviderId::Claude]);
        assert_eq!(chats[1].title, "Old question");
    }

    #[test]
    fn a_file_written_minutes_ago_counts_as_live() {
        let dir = jev_testkit::temp_folder::Dir::new();
        let file = dir.path().join("s.json");
        std::fs::write(&file, "{}").unwrap();
        let now = SystemTime::now();
        assert!(recently_written(&file, now));
        assert!(!recently_written(&file, now + LIVE_WINDOW + Duration::from_secs(1)));
        assert!(!recently_written(&dir.path().join("missing.json"), now));
    }
}
