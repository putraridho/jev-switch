//! The model chosen for one attempt, and one started attempt with what came of it.

use jev_backend::{McpAttachment, ModelSwap, TurnError, TurnOutcome};
use jev_catalog::domain::model_table::ModelSpec;
use jev_routing::domain::decide::RoutingState;
use crate::domain::route_facts::RouteFacts;
use crate::domain::turn_check::ToolStep;

/// The model chosen for one attempt.
pub(super) struct Chosen {
    pub(super) spec: &'static ModelSpec,
    pub(super) reason: String,
    /// The same decision with its parts, for [`Ui::route_facts`].
    pub(super) facts: RouteFacts,
    /// The routing state after the decision; kept only if the attempt succeeds.
    pub(super) state: RoutingState,
    /// Legacy mode only: the tier index, to feed back into [`Sticky`].
    pub(super) legacy_tier: Option<usize>,
    /// Orchestration: the delegate tool to attach, when this model is the planner.
    pub(super) mcp: Option<McpAttachment>,
    /// What the person should be told before it starts: the model they asked for cannot
    /// take the turn.
    pub(super) notice: Option<String>,
}

/// The prompt with what the person added while the turn ran, as the turn (and a retry of it)
/// has it.
pub(super) fn with_steered(prompt: &str, steered: &[String]) -> String {
    steered.iter().fold(prompt.to_string(), |all, text| format!("{all}\n\n(added while it ran) {text}"))
}

/// One started attempt and what came of it.
pub(super) struct Attempt {
    pub(super) chosen: Chosen,
    pub(super) tools: Vec<String>,
    /// The tool calls and their results in the order they came, to tell whether the turn
    /// already ran the check.
    pub(super) steps: Vec<ToolStep>,
    /// How many of those tool calls failed.
    pub(super) tool_errors: u32,
    /// Messages the person typed during the attempt that the model took into the turn.
    pub(super) steered: Vec<String>,
    pub(super) wall_ms: u64,
    pub(super) result: Result<TurnOutcome, TurnError>,
    /// The attempt failed after it had produced text, which was therefore never shown.
    pub(super) discarded: bool,
    /// The user cancelled it; `result` then holds a placeholder error that is never acted on.
    pub(super) cancelled: bool,
    /// Tool outputs that said they left processes running.
    pub(super) background_results: usize,
    /// The backend already said that work was left running.
    pub(super) background_noticed: bool,
    /// An "always" answer saved a permission rule during the attempt.
    pub(super) saved_rule: bool,
    /// The backend served a different model than requested (the AI Controller's swap notice).
    pub(super) swap: Option<ModelSwap>,
}

impl Attempt {
    /// How it failed, for the route line of the next attempt: `codex failed (network)`.
    /// `None` when it did not fail.
    pub(super) fn failure(&self) -> Option<String> {
        let err = self.result.as_ref().err()?;
        Some(crate::domain::failover::failed_words(self.chosen.spec.provider, &err.kind))
    }
}
