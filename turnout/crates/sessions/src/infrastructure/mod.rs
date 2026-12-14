//! Live `jev-chat-core` session history mapper and design fixtures for `SessionsPane`.

use jev_chat_core::ipc::{ChatBackgroundSession, ChatHistoryEntry};
use turnout_kit::Status;

use crate::domain::{FolderInfo, SessionGroup, SessionSummary, SessionsSidebar};

fn row(id: &str, title: &str, time: &str, note: &str, status: Status, selected: bool) -> SessionSummary {
    SessionSummary {
        id: id.into(),
        title: title.into(),
        time: time.into(),
        note: note.into(),
        status,
        selected,
        in_folder: true,
    }
}

/// Default `SessionsPane` fixture from `Turnout.tsx`, parameterized by the selected top row.
pub fn default_sidebar(selected_title: &str, selected_note: &str, selected_status: Status) -> SessionsSidebar {
    sidebar_with_meta("2 active", selected_title, selected_note, selected_status)
}

/// `SessionsPane` fixture for screen `6.1 · Review changes` (`meta = "6"`).
pub fn review_changes_sidebar() -> SessionsSidebar {
    sidebar_with_meta("6", "Empty input error", "Done · 2 files to review", Status::Done)
}

fn sidebar_with_meta(meta: &str, selected_title: &str, selected_note: &str, selected_status: Status) -> SessionsSidebar {
    SessionsSidebar {
        meta: meta.into(),
        groups: vec![
            SessionGroup {
                label: None,
                rows: vec![
                    row("s-1", selected_title, "now", selected_note, selected_status, true),
                    row("s-2", "Docs for the router", "2m", "Wants to run a command", Status::Needs, false),
                    row("s-3", "Retry on timeout", "5m", "Step 2 of 6", Status::Working, false),
                    row("s-4", "Rename config keys", "1h", "", Status::Idle, false),
                ],
            },
            SessionGroup {
                label: Some("Yesterday".into()),
                rows: vec![
                    row("s-5", "Bump to 1.51.1", "Tue", "", Status::Idle, false),
                    row("s-6", "Router retries", "Tue", "", Status::Idle, false),
                ],
            },
        ],
        folder: FolderInfo { name: "parser".into(), path: "~/proj/parser".into() },
    }
}

/// `SessionsPane` fixture for screen `1.2 · Session open in the terminal too`.
pub fn shared_terminal_sidebar() -> SessionsSidebar {
    SessionsSidebar {
        meta: "6".into(),
        groups: vec![
            SessionGroup {
                label: None,
                rows: vec![
                    row("s-1", "Empty input error", "now", "Codex working · also open in terminal", Status::Working, true),
                    row("s-2", "Speed up the lexer", "2m", "Claude · benchmarking, step 4 of 6", Status::Working, false),
                    row("s-3", "Rename Token enum", "1h", "Done · 3 files changed", Status::Done, false),
                    row("s-4", "Add Token::Eof", "2h", "Done · 1 file changed", Status::Done, false),
                ],
            },
            SessionGroup {
                label: Some("Yesterday".into()),
                rows: vec![
                    row("s-5", "Fix CI on Windows", "Sat", "Done · jev-switch", Status::Done, false),
                    row("s-6", "Explain the parser", "Sat", "Answered", Status::Done, false),
                ],
            },
        ],
        folder: FolderInfo { name: "parser".into(), path: "~/proj/parser".into() },
    }
}

/// Maps live `jev-chat-core` background sessions and saved history entries into `SessionsSidebar`.
pub fn sidebar_from_live_history(
    folder_path: &str,
    background: &[ChatBackgroundSession],
    history: &[ChatHistoryEntry],
) -> SessionsSidebar {
    let mut rows = Vec::new();
    let mut active_count = 0_usize;
    for bg in background {
        if bg.busy || bg.waiting {
            active_count += 1;
        }
        let status = if bg.waiting {
            Status::Needs
        } else if bg.busy {
            Status::Working
        } else {
            Status::Done
        };
        let note = if bg.waiting {
            "Waiting on you".to_owned()
        } else if let Some(last) = bg.tools.last() {
            last.summary.clone()
        } else {
            String::new()
        };
        rows.push(SessionSummary {
            id: format!("bg-{}", bg.chat_id),
            title: bg.title.clone(),
            time: "now".into(),
            note,
            status,
            selected: false,
            in_folder: true,
        });
    }
    let folder_name = std::path::Path::new(folder_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(folder_path);
    for entry in history.iter().filter(|e| !e.archived).take(60) {
        let in_folder = entry.project == folder_path
            || entry.project == folder_name
            || std::path::Path::new(&entry.project)
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == folder_name);
        rows.push(SessionSummary {
            id: entry.path.clone(),
            title: if entry.title.is_empty() { "Untitled session".into() } else { entry.title.clone() },
            time: format!("{}t", entry.turns),
            note: String::new(),
            status: if entry.current { Status::Done } else { Status::Idle },
            selected: entry.current,
            in_folder,
        });
    }
    let meta = if active_count > 0 {
        format!("{active_count} active")
    } else if !rows.is_empty() {
        format!("{}", rows.len())
    } else {
        String::new()
    };
    SessionsSidebar {
        meta,
        groups: vec![SessionGroup { label: None, rows }],
        folder: FolderInfo::from_display_path(folder_path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_sidebar_has_six_sessions_across_two_groups() {
        let sb = default_sidebar("Empty input error", "Step 47 of 120", Status::Working);
        assert_eq!(sb.groups.len(), 2);
        assert_eq!(sb.groups[0].rows.len(), 4);
        assert_eq!(sb.groups[1].rows.len(), 2);
    }
}
