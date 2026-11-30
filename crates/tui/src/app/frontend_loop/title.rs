//! A session title written by a small model after the first reply, so the tab and header say
//! what the session was about and what came of it instead of repeating the first line typed.
//!
//! One isolated call through the user's own `claude` CLI: no tools, no MCP servers, no
//! settings or project memory, nothing saved. Any failure leaves the first-message name in
//! place.

use std::time::Duration;

use jev_chat::domain::message::Message;
use jev_chat::infrastructure::claude_print_cli::{Anthropic, MODEL_CHEAP};

use crate::console::front::FrontMsg;
use crate::render::session_title::{auto_title, clean_title, title_request, TITLE_SYSTEM};
use crate::repl::session::Repl;

/// The title call is abandoned after this long; the session keeps working meanwhile.
const LIMIT: Duration = Duration::from_secs(45);

/// Asks the cheap model for a title built from the first prompt and the start of the first
/// reply. `None` on any failure: the CLI missing or logged out, a timeout, an unusable answer.
pub(super) async fn generate(prompt: &str, reply: &str) -> Option<String> {
    let client = Anthropic::from_env().ok()?;
    let messages = [Message::user(title_request(prompt, reply))];
    let (answer, _) = tokio::time::timeout(LIMIT, client.complete(MODEL_CHEAP, Some(TITLE_SYSTEM), &messages, 0)).await.ok()?.ok()?;
    clean_title(&answer)
}

/// Whether `current` is still the name `first_prompt` gave the session automatically. A
/// `/rename` since then must not be overwritten by a title that was asked for earlier.
pub(super) fn is_auto_name(first_prompt: Option<&str>, current: Option<&str>) -> bool {
    let Some(prompt) = first_prompt else { return false };
    let auto = auto_title(prompt);
    !auto.is_empty() && current == Some(auto.as_str())
}

/// Whether the session still carries the name its first message gave it.
pub(super) fn still_auto_named(repl: &Repl) -> bool {
    let prompt = repl.engine.sessions.first_prompt();
    is_auto_name(prompt.as_deref(), repl.engine.sessions.name())
}

/// Whether the model-written title runs; `JEV_TITLE=off` turns it off.
fn enabled() -> bool {
    let off = jev_shared::infrastructure::env_file::lookup("JEV_TITLE").is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "0" | "false" | "no"));
    !off
}

/// Asks for the generated title once, after the session's first answered turn, and only
/// while the name is still the automatic one. The answer arrives at the front, where it
/// replaces that name if it is still in place.
pub(super) fn ask_once(repl: &Repl, asked: &mut bool) {
    if *asked || !enabled() || repl.engine.sessions.turns() != 1 || !still_auto_named(repl) {
        return;
    }
    let (Some(prompt), Some(reply)) = (repl.engine.sessions.first_prompt(), repl.engine.last_answer().map(str::to_string)) else {
        return;
    };
    if reply.trim().is_empty() {
        return;
    }
    let Some(front) = repl.console.front() else { return };
    *asked = true;
    tokio::spawn(async move {
        if let Some(title) = generate(&prompt, &reply).await {
            front.send(FrontMsg::SessionTitle(title));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_only_replaces_the_name_the_first_message_gave() {
        assert!(is_auto_name(Some("fix the parser bug"), Some("Fix the parser bug")));
        assert!(!is_auto_name(Some("fix the parser bug"), Some("Parser")), "renamed");
        assert!(!is_auto_name(Some("fix the parser bug"), None), "no name yet");
        assert!(!is_auto_name(None, Some("Fix it")), "nothing was asked");
        assert!(!is_auto_name(Some("/model codex"), Some("")), "a command is no name");
    }
}
