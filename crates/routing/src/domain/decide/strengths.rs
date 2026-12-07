//! Work Antigravity (the Gemini provider) is best at, beyond its places in the static chains:
//! reading a long context, and a video, which it reads itself where other providers see frames
//! or nothing. On such a turn its models go to the front of the chain, in their chain order,
//! and everything else keeps its order behind them.

use jev_catalog::domain::model_table::{ModelSpec, TaskType};
use jev_shared::ProviderId;

/// Session context, in tokens, from which a reading turn counts as long-context work.
pub const LONG_CONTEXT_TOKENS: u64 = 200_000;

/// File extensions read as video.
const VIDEO_EXTENSIONS: [&str; 8] = ["mp4", "mov", "webm", "mkv", "avi", "m4v", "mpeg", "mpg"];

/// The prompt names a video file (a dropped or attached path ending in a video extension).
pub fn mentions_video(prompt: &str) -> bool {
    prompt.split_whitespace().any(|word| {
        let word = word.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '(' | ')' | '[' | ']' | ',' | ';'));
        let Some((stem, ext)) = word.rsplit_once('.') else { return false };
        !stem.is_empty() && VIDEO_EXTENSIONS.iter().any(|v| ext.eq_ignore_ascii_case(v))
    })
}

/// Kinds of work that mostly read: where a long context is Antigravity's strength.
fn reads(task: TaskType) -> bool {
    matches!(task, TaskType::Review | TaskType::Explain | TaskType::CurrentInfo | TaskType::Docs | TaskType::Unclear)
}

/// Why this turn favours Antigravity, if it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    Video,
    LongContext,
}

impl Strength {
    /// The words for the route line.
    pub fn note(self) -> &'static str {
        match self {
            Self::Video => "a video is attached: Antigravity reads it itself",
            Self::LongContext => "long context: Antigravity reads it best",
        }
    }
}

/// Whether this turn favours Antigravity, and why.
pub fn strength(task: TaskType, context_tokens: u64, video: bool) -> Option<Strength> {
    if video {
        Some(Strength::Video)
    } else if reads(task) && context_tokens >= LONG_CONTEXT_TOKENS {
        Some(Strength::LongContext)
    } else {
        None
    }
}

/// `chain` with Antigravity's models first (a stable partition), or `None` when it holds none.
pub fn antigravity_first(chain: &[&'static ModelSpec]) -> Option<Vec<&'static ModelSpec>> {
    let (first, rest): (Vec<_>, Vec<_>) = chain.iter().copied().partition(|s| s.provider == ProviderId::Gemini);
    (!first.is_empty()).then(|| first.into_iter().chain(rest).collect())
}
