//! The words the monitor says where the files say nothing better, and the sentences it builds
//! about an approval. Every sentence the person reads that has logic lives here, not in the
//! adapters that read jev-code's files and the desktop chat service.

/// A terminal turn's provider: jev-code routes it, the marker does not say to whom.
pub const TERMINAL_PROVIDER: &str = "jev-code";
/// …and its model.
pub const AUTO_MODEL: &str = "Auto";
/// A desktop chat routed automatically.
pub const AUTO_PROVIDER: &str = "Auto";
/// A terminal turn with no prompt on its marker.
pub const TERMINAL_TITLE: &str = "Terminal session";
/// What a terminal turn is doing: the marker only says it runs.
pub const TERMINAL_SUMMARY: &str = "Running a turn in a terminal.";
/// A chat with nothing said yet.
pub const NEW_SESSION: &str = "New session";
/// A worker that has made no tool call yet.
pub const WORKER_STARTING: &str = "Starting.";
/// A worker whose server is gone while it ran.
pub const SERVER_GONE: &str = "its server stopped";
/// A desktop chat working with nothing streamed yet.
pub const WORKING: &str = "Working on it.";
/// A chat whose last turn answered.
pub const DONE: &str = "done";
/// A chat whose last turn failed.
pub const FAILED: &str = "failed";
/// A chat no model could take.
pub const NO_ROUTE: &str = "no model could take it";
/// A chat the person stopped.
pub const CANCELLED: &str = "stopped by you";
/// The rail's short form of an approval in a chat behind the front one.
pub const BEHIND_SHORT: &str = "an approval";
/// What the monitor can say about that approval: the service shows only the front chat.
pub const BEHIND_EXPLANATION: &str = "This chat runs behind the open one. Allow or Deny brings it to the front first.";
/// A terminal agent's waiting board card: the question is open in its terminal too.
pub const ALSO_IN_TERMINAL: &str = "\u{25b8}_ also asked in its terminal";

/// The peek's line under a terminal agent's question or approval.
pub fn also_asked_in_terminal(repo: &str) -> String {
    if repo.is_empty() {
        "Also asked in its terminal. The first answer wins.".to_owned()
    } else {
        format!("Also asked in its terminal ({repo}). The first answer wins.")
    }
}

/// The policy part when the command reaches outside the workspace.
pub const OUTSIDE: &str = "outside the workspace";

/// How a chat is allowed to act, as the approval card names it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Asks before anything.
    Ask,
    /// Edits freely, asks for the rest.
    Edit,
    /// Plans without acting.
    Plan,
    /// Decides for itself inside the workspace.
    Auto,
}

impl Mode {
    /// "Ask mode", "Edit mode", "Plan mode", "Auto mode".
    pub fn word(self) -> &'static str {
        match self {
            Self::Ask => "Ask mode",
            Self::Edit => "Edit mode",
            Self::Plan => "Plan mode",
            Self::Auto => "Auto mode",
        }
    }
}

/// A worker with no title: "Worker 3".
pub fn worker_title(id: impl std::fmt::Display) -> String {
    format!("Worker {id}")
}

/// What an approval in `mode` says: its explanation, then its policy line. `blocked_path` is
/// the place outside the workspace the tool reaches, when it does.
pub fn approval_words(tool: &str, blocked_path: Option<&str>, mode: Mode) -> (String, String) {
    match blocked_path {
        Some(path) => (
            format!("{tool} reaches {path}, outside the workspace, so it asked."),
            format!("{} · {OUTSIDE}", mode.word()),
        ),
        None => (format!("{tool} needs your approval in {}.", mode.word()), mode.word().to_owned()),
    }
}

/// The empty board's title.
pub const BOARD_EMPTY_TITLE: &str = "No sessions running yet";

/// The empty board's line: what the board is for and how to fill it.
pub const BOARD_EMPTY_BODY: &str = "This board shows every session at once: the ones working, the ones waiting for your answer or approval, and the ones that finished. Start a session, press New for another, and come back here to watch them all side by side.";

/// The empty board's button: a new session in Chat.
pub const BOARD_EMPTY_START: &str = "Start a session";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_approval_outside_the_workspace_says_where_it_reaches() {
        let (explanation, policy) = approval_words("Bash", Some("/etc"), Mode::Auto);
        assert_eq!(explanation, "Bash reaches /etc, outside the workspace, so it asked.");
        assert_eq!(policy, "Auto mode · outside the workspace");
    }

    #[test]
    fn an_approval_inside_names_only_the_mode() {
        let (explanation, policy) = approval_words("Edit", None, Mode::Ask);
        assert_eq!(explanation, "Edit needs your approval in Ask mode.");
        assert_eq!(policy, "Ask mode");
    }

    #[test]
    fn an_untitled_worker_is_numbered() {
        assert_eq!(worker_title(3), "Worker 3");
    }
}
