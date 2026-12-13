//! The saved sessions of every folder, from jev-code's own session store (the list the
//! terminal's `/resume` reads).

use jev_embed as engine;

use crate::application::HistoryPort;
use crate::domain::elsewhere::Place;
use crate::domain::session::{SessionMark, SessionRow};

/// The place a program holding a session is, from what it wrote.
pub fn place_of(surface: &str) -> Place {
    if surface == engine::live::DESKTOP {
        Place::Turnout
    } else {
        Place::Terminal
    }
}

/// jev-code's session store.
pub struct SavedSessions;

impl HistoryPort for SavedSessions {
    fn sessions(&self, limit: usize) -> Vec<SessionRow> {
        let open: Vec<engine::live::Open> = engine::state_dir()
            .map(|state| engine::live::others(&state, &|o| engine::live::process_alive(o.pid)))
            .unwrap_or_default();
        engine::chat_page(None, limit)
            .chats
            .into_iter()
            .map(|c| SessionRow {
                also_open: open
                    .iter()
                    .find(|o| std::path::Path::new(&o.session) == c.path)
                    .map(|o| place_of(&o.surface)),
                key: c.path.display().to_string(),
                title: c.title,
                folder: c.project.display().to_string(),
                saved_ms: c.saved_ms,
                turns: c.turns,
                pinned: c.pinned,
            })
            .collect()
    }

    fn mark(&self, key: &str, mark: SessionMark) -> Result<(), String> {
        let mark = match mark {
            SessionMark::Pin(on) => engine::Mark::Pin(on),
            SessionMark::Archive(on) => engine::Mark::Archive(on),
        };
        engine::mark_chat(std::path::Path::new(key), &mark)
    }
}
