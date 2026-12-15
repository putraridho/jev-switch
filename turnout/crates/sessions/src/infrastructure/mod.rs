//! Live `jev-chat-core` session history mapper and design fixtures for `SessionsPane`.

use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local, TimeZone};
use jev_chat_core::ipc::{ChatBackgroundSession, ChatHistoryEntry};
use turnout_kit::Status;

use crate::domain::{FolderInfo, SessionGroup, SessionSummary, SessionsSidebar};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DayBucket {
    Today,
    Yesterday,
    Earlier,
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn session_time_and_bucket<Tz: TimeZone>(
    saved_ms: u64,
    turns: u32,
    now_ms: u64,
    tz: &Tz,
) -> (String, DayBucket)
where
    Tz::Offset: std::fmt::Display,
{
    if saved_ms == 0 {
        return (format!("{turns}t"), DayBucket::Today);
    }
    let Some(saved_utc) = i64::try_from(saved_ms).ok().and_then(DateTime::from_timestamp_millis) else {
        return (format!("{turns}t"), DayBucket::Today);
    };
    let Some(now_utc) = i64::try_from(now_ms).ok().and_then(DateTime::from_timestamp_millis) else {
        return (format!("{turns}t"), DayBucket::Today);
    };
    let saved_local = saved_utc.with_timezone(tz);
    let now_local = now_utc.with_timezone(tz);
    let days_ago = now_local.date_naive().signed_duration_since(saved_local.date_naive()).num_days();
    if days_ago <= 0 {
        let secs = now_ms.saturating_sub(saved_ms) / 1000;
        let label = if secs < 60 {
            "now".to_owned()
        } else if secs < 3600 {
            format!("{}m", secs / 60)
        } else {
            format!("{}h", secs / 3600)
        };
        (label, DayBucket::Today)
    } else if days_ago == 1 {
        (saved_local.format("%a").to_string(), DayBucket::Yesterday)
    } else if days_ago < 7 {
        (saved_local.format("%a").to_string(), DayBucket::Earlier)
    } else {
        (saved_local.format("%b %-d").to_string(), DayBucket::Earlier)
    }
}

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
    sidebar_from_live_history_at(folder_path, background, history, now_epoch_ms(), &Local)
}

fn sidebar_from_live_history_at<Tz: TimeZone>(
    folder_path: &str,
    background: &[ChatBackgroundSession],
    history: &[ChatHistoryEntry],
    now_ms: u64,
    tz: &Tz,
) -> SessionsSidebar
where
    Tz::Offset: std::fmt::Display,
{
    let mut today_rows = Vec::new();
    let mut yesterday_rows = Vec::new();
    let mut earlier_rows = Vec::new();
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
        today_rows.push(SessionSummary {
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
        let (time, bucket) = session_time_and_bucket(entry.saved_ms, entry.turns, now_ms, tz);
        let summary = SessionSummary {
            id: entry.path.clone(),
            title: if entry.title.is_empty() { "Untitled session".into() } else { entry.title.clone() },
            time,
            note: String::new(),
            status: if entry.current { Status::Done } else { Status::Idle },
            selected: entry.current,
            in_folder,
        };
        match bucket {
            DayBucket::Today => today_rows.push(summary),
            DayBucket::Yesterday => yesterday_rows.push(summary),
            DayBucket::Earlier => earlier_rows.push(summary),
        }
    }
    let total_rows = today_rows.len() + yesterday_rows.len() + earlier_rows.len();
    let meta = if active_count > 0 {
        format!("{active_count} active")
    } else if total_rows > 0 {
        format!("{total_rows}")
    } else {
        String::new()
    };
    let mut groups = vec![SessionGroup { label: None, rows: today_rows }];
    if !yesterday_rows.is_empty() {
        groups.push(SessionGroup { label: Some("Yesterday".into()), rows: yesterday_rows });
    }
    if !earlier_rows.is_empty() {
        groups.push(SessionGroup { label: Some("Earlier".into()), rows: earlier_rows });
    }
    SessionsSidebar {
        meta,
        groups,
        folder: FolderInfo::from_display_path(folder_path),
    }
}

#[cfg(test)]
mod tests {
    use chrono::FixedOffset;

    use super::*;

    #[test]
    fn default_sidebar_has_six_sessions_across_two_groups() {
        let sb = default_sidebar("Empty input error", "Step 47 of 120", Status::Working);
        assert_eq!(sb.groups.len(), 2);
        assert_eq!(sb.groups[0].rows.len(), 4);
        assert_eq!(sb.groups[1].rows.len(), 2);
    }

    #[test]
    fn live_history_formats_relative_time_and_groups_by_day() {
        let utc = FixedOffset::east_opt(0).unwrap();
        // 2026-12-15 14:00:00 UTC (Tuesday)
        let now_ms = 1_797_343_200_000_u64;
        let entry = |title: &str, saved_ms: u64| ChatHistoryEntry {
            path: title.into(),
            project: "/proj/parser".into(),
            title: title.into(),
            saved_ms,
            turns: 3,
            providers: vec![],
            pinned: false,
            tags: vec![],
            archived: false,
            current: false,
        };
        let history = vec![
            entry("Just now", now_ms - 20_000),
            entry("Two mins", now_ms - 2 * 60_000),
            entry("Two hours", now_ms - 2 * 3_600_000),
            entry("Yesterday", now_ms - 24 * 3_600_000),
            entry("Three days ago", now_ms - 3 * 86_400_000),
            entry("Two weeks ago", now_ms - 14 * 86_400_000),
        ];

        let sb = sidebar_from_live_history_at("/proj/parser", &[], &history, now_ms, &utc);
        assert_eq!(sb.groups.len(), 3);
        assert_eq!(sb.groups[0].label, None);
        assert_eq!(
            sb.groups[0].rows.iter().map(|r| r.time.as_str()).collect::<Vec<_>>(),
            vec!["now", "2m", "2h"]
        );
        assert_eq!(sb.groups[1].label.as_deref(), Some("Yesterday"));
        assert_eq!(sb.groups[1].rows[0].time, "Mon");
        assert_eq!(sb.groups[2].label.as_deref(), Some("Earlier"));
        assert_eq!(sb.groups[2].rows[0].time, "Sat");
        assert_eq!(sb.groups[2].rows[1].time, "Dec 1");
    }
}
