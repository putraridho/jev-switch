//! "Waiting for you": what the tray and the desktop notification say while a chat turn waits
//! on the person (a tool approval). Pure: the shell decides when to show it.

use crate::ipc::ChatSessionState;
use jev_usage_core::text::provider_name;

/// The words for a turn that waits on the person.
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct WaitingNote {
    /// "Claude is waiting for you" (or "Chat is waiting for you" before a route is known).
    pub headline: String,
    /// What it asks, and what to do: "Run pnpm test? Open Flashboard to answer."
    pub detail: String,
    /// The approval it waits on, so the same wait is announced once.
    pub request_id: String,
}

impl WaitingNote {
    /// The tray menu row: "Chat · Claude is waiting for you".
    pub fn tray_label(&self) -> String {
        format!("Chat · {}", self.headline)
    }
}

/// The longest request summary a note quotes, in characters.
const SUMMARY_MAX: usize = 80;

/// The note for `state`, or `None` when no turn waits on the person.
pub fn waiting_note(state: &ChatSessionState) -> Option<WaitingNote> {
    let prompt = state.pending_permission.as_ref()?;
    let who = state
        .active_route
        .as_ref()
        .map_or("Chat", |route| provider_name(route.provider));
    let summary = one_line(&prompt.summary);
    let asks = if summary.is_empty() {
        format!("Allow {}?", prompt.tool)
    } else {
        format!("{summary}?")
    };
    Some(WaitingNote {
        headline: format!("{who} is waiting for you"),
        detail: format!("{asks} Open Flashboard to answer."),
        request_id: prompt.request_id.clone(),
    })
}

/// The first line of `text`, cut to [`SUMMARY_MAX`] characters with an ellipsis.
fn one_line(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default().trim();
    if line.chars().count() <= SUMMARY_MAX {
        return line.to_owned();
    }
    let mut cut: String = line.chars().take(SUMMARY_MAX.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;
    use crate::ipc::{ChatPermissionPrompt, ChatRouteInfo};
    use jev_usage_core::provider::ProviderKey;

    fn empty_state() -> ChatSessionState {
        ChatSessionState::fresh(
            String::new(),
            Vec::new(),
            crate::choices::ChatChoices::default(),
        )
    }

    fn prompt(summary: &str) -> ChatPermissionPrompt {
        ChatPermissionPrompt {
            request_id: "perm_1_a".into(),
            tool: "Bash".into(),
            summary: summary.into(),
            blocked_path: None,
            can_always: true,
            always_label: None,
            edit: None,
        }
    }

    #[test]
    fn nothing_waits_without_a_pending_approval() {
        assert_eq!(waiting_note(&empty_state()), None);
    }

    #[test]
    fn the_note_names_the_provider_and_what_it_asks() {
        let mut st = empty_state();
        st.pending_permission = Some(prompt("Run pnpm test --filter settings"));
        st.active_route = Some(ChatRouteInfo {
            provider: ProviderKey::Claude,
            model: "m".into(),
            task: "t".into(),
            reason: "r".into(),
            switched_provider: false,
        });
        let note = waiting_note(&st).unwrap();
        assert_eq!(note.headline, "Claude is waiting for you");
        assert_eq!(
            note.detail,
            "Run pnpm test --filter settings? Open Flashboard to answer."
        );
        assert_eq!(note.tray_label(), "Chat · Claude is waiting for you");
        assert_eq!(note.request_id, "perm_1_a");
    }

    #[test]
    fn a_long_or_empty_summary_stays_one_short_line() {
        let mut st = empty_state();
        st.pending_permission = Some(prompt(&format!("{}\nsecond", "x".repeat(200))));
        let note = waiting_note(&st).unwrap();
        assert_eq!(note.headline, "Chat is waiting for you");
        assert!(note.detail.starts_with(&"x".repeat(79)));
        assert!(note.detail.contains('…') && !note.detail.contains("second"));
        st.pending_permission = Some(prompt("  "));
        assert_eq!(
            waiting_note(&st).unwrap().detail,
            "Allow Bash? Open Flashboard to answer."
        );
    }
}
