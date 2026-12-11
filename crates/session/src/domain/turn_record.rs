//! One turn as the hand-off remembers it, and the notes that stand in for turns without an answer.

use jev_shared::ProviderId;

/// One finished (or failed) turn, as the hand-off needs to remember it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnRecord {
    pub prompt: String,
    pub provider: ProviderId,
    pub model: String,
    pub reply: String,
    /// `Event::Tool` summaries seen during the turn, in order.
    pub tools: Vec<String>,
    pub ok: bool,
    /// When it was asked, how long it took and how it was routed, to show it again as it was.
    pub shown: TurnShown,
}

/// What a reopened session shows about a turn besides its words. Zero and empty where the
/// turn was saved before these were kept, or was never timed (an imported session).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TurnShown {
    /// When the prompt was sent, in ms since 1970.
    pub asked_ms: u64,
    /// How long the turn ran, in ms.
    pub took_ms: u64,
    /// The route line, e.g. `task: explain (0.91) → claude sonnet-5-5; first turn`.
    pub route: String,
}

/// What files put back from outside (an editor checkpoint) say in the next catch-up.
pub const ROLLBACK_NOTE: &str = "(these files were rolled back outside this conversation; earlier edits to them are gone, so read them again)";

/// What the next catch-up says about an undone turn.
pub const UNDO_NOTE: &str = "(the user undid the changes of the previous turn)";

/// What a turn that the user cancelled says in the next catch-up.
pub const INTERRUPTED_NOTE: &str = "(interrupted by the user before it finished; files may be partly changed)";
