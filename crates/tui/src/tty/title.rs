//! Look away from a long turn: the terminal's title bar says what the agent is doing. The
//! bell rings when a long turn ends (see `repl::session::turn`) and when something new waits
//! on you (see `app::frontend_loop::signal`).

/// What the agent is doing, as the title bar says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Idle,
    Running,
    /// Waiting for an approval or an answer.
    Waiting,
    Done,
    Failed,
}

impl Activity {
    fn mark(self) -> &'static str {
        match self {
            Self::Idle => "○",
            Self::Running => "●",
            Self::Waiting => "?",
            Self::Done => "✓",
            Self::Failed => "✗",
        }
    }
}

/// The OSC sequence that sets the tab title: the activity mark and the thread's name
/// (`● Parser fix`), or `● jev-code` when it has none. Control characters in the name are
/// dropped so a name can never end the sequence.
pub fn title_sequence(activity: Activity, session: &str) -> String {
    let name: String = session.chars().filter(|c| !c.is_control()).collect();
    let name = name.trim();
    let name = if name.is_empty() { "jev-code" } else { name };
    format!("\x1b]0;{} {name}\x07", activity.mark())
}

/// Whether a `JEV_BELL` value turns the bell off (`off`, `0`, `false`, `no`, any case).
pub fn bell_off(setting: Option<&str>) -> bool {
    setting.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "0" | "false" | "no"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_says_what_is_happening() {
        assert_eq!(title_sequence(Activity::Running, "parser fix"), "\x1b]0;● parser fix\x07");
        assert_eq!(title_sequence(Activity::Done, ""), "\x1b]0;✓ jev-code\x07");
        assert_eq!(title_sequence(Activity::Waiting, "x"), "\x1b]0;? x\x07");
    }

    #[test]
    fn a_session_name_cannot_inject_escapes() {
        let t = title_sequence(Activity::Idle, "a\x07\x1b]0;evil\x07b");
        assert_eq!(t.matches('\x07').count(), 1, "only the terminator: {t:?}");
        assert_eq!(t.matches('\x1b').count(), 1);
    }

    #[test]
    fn bell_setting() {
        assert!(!bell_off(None) && !bell_off(Some("on")) && !bell_off(Some("1")));
        assert!(bell_off(Some("off")) && bell_off(Some(" No ")) && bell_off(Some("FALSE")) && bell_off(Some("0")));
    }
}
