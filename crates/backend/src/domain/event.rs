//! What a backend finds in one line of a CLI's output.

use super::plan_usage::PlanUsage;
use jev_approval::domain::permission_request::PermissionRequest;
use jev_shared::Usage;

/// The terminal success event of a CLI's stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finish {
    pub text: String,
    pub session_id: Option<String>,
    pub usage: Usage,
}

/// A provider served a different model than the one requested (the AI Controller's switch
/// notice). Carried as an event so the engine can show the real model and steer away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSwap {
    pub served: String,
    pub requested: String,
}

impl ModelSwap {
    /// Whether the model served is `asked` after all: the notice may spell it in another case
    /// or behind a vendor prefix (`openai/gpt-6.1-sol`), which is no swap.
    pub fn serves(&self, asked: &str) -> bool {
        let served = self.served.rsplit('/').next().unwrap_or_default();
        served.eq_ignore_ascii_case(asked)
    }
}

/// One thing a backend found in one stdout line.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// One-line summary of a tool call, like "Bash cargo test".
    Tool(String),
    /// The model's reasoning before it acts (extended thinking), never part of the answer.
    Thinking(String),
    /// What a tool call returned, as the CLI reported it (the text may be long; the screen
    /// shows a line of it). `ok` is false when the tool failed. `exit` is a command's exit
    /// code, when the CLI reports one.
    ToolResult { ok: bool, text: String, exit: Option<i32> },
    /// The change an edit tool is about to make: the file, the lines it takes out and the
    /// lines it puts in (a whole new file has nothing taken out).
    Edit { path: String, removed: Vec<String>, added: Vec<String> },
    /// Assistant text: part of the answer.
    Text(String),
    /// A piece of assistant text as it is written, in order. For the screen only: the whole
    /// text still arrives once as [`Event::Text`] (or in [`Finish::text`]).
    TextDelta(String),
    /// A diagnostic about the turn that is never part of the answer: a tool call that was
    /// denied or failed, with what to do about it. Shown on stderr as it happens.
    Hint(String),
    Finished(Finish),
    Failed { message: String },
    /// The provider said it served a different model than requested; see [`ModelSwap`].
    ModelSwap(ModelSwap),
    Plan(PlanUsage),
    /// The CLI is waiting for the host to say whether it may run a tool. Only backends
    /// that are [`Backend::interactive`] produce it; [`run_turn_with`] answers it through
    /// the [`Approver`] and it never reaches `on_event`.
    PermissionRequest(PermissionRequest),
    /// A server asks the person for information, regardless of tool permission mode.
    ElicitationRequest(super::elicitation::ElicitationRequest),
    /// The model asks the person questions (Claude's `AskUserQuestion`). Answered through the
    /// [`Approver`]'s questioner like a permission request; it never reaches `on_event`.
    QuestionRequest(jev_approval::domain::question::QuestionRequest),
    /// The CLI no longer needs the answer to a permission or elicitation request `id` (the turn was interrupted, a
    /// hook settled it, it timed out). [`run_turn_with`] drops the pending question, tells the
    /// [`Approver`] through its corresponding withdrawal callback and writes no answer; it never reaches
    /// `on_event`. An id that is not waiting (answered already, or not a question) is ignored.
    PermissionWithdrawn { id: String },
    /// A message the person typed while the turn ran (see [`Backend::steer_line`]) was picked
    /// up by the model: it is part of this turn now. The text is the message as sent.
    /// Backends report every user message they echo; [`run_turn_steered`] passes on only the
    /// ones it sent, and the person's own prompt is never one of them.
    Steered(String),
}
