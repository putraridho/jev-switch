//! The side chat's samples: the design's answer about `onConfirmationRequired`, or no room
//! anywhere (the "Couldn't answer" frame).

use crate::application::side_chat::{AskAside, SideAnswer};
use crate::domain::side_chat::{Answer, Cost};
use crate::domain::transcript::ClockTime;

/// The design's question, asked while Codex reviews PR 2598.
pub const QUESTION: &str = "What is `onConfirmationRequired` supposed to resolve to?";
/// The follow-up still being answered.
pub const FOLLOW_UP: &str = "Is that the same bug Codex is looking at?";
/// The design's answer.
pub const ANSWER: &str = "A `Promise<boolean>`: `true` when the person confirms, `false` when they cancel. The caller hides the modal only on `false`, which is why it stays open after a confirm.";
/// Why the failing sample couldn't answer.
pub const NO_ROOM: &str = "Claude and Antigravity are at their limits until 3:10 PM, and Codex is busy with the main turn.";

/// The design's answered exchange.
pub fn answered() -> Answer {
    Answer::Answered { provider: "Claude".into(), model: "Haiku 5.5".into(), text: ANSWER.into(), cost: Cost { new: 312, cached: 14_200 } }
}

/// Answers every question with the design's answer, or fails each with [`NO_ROOM`].
#[derive(Clone, Copy, Debug, Default)]
pub struct SampleAside {
    /// No provider has room.
    pub fails: bool,
}

impl AskAside for SampleAside {
    fn now(&self) -> ClockTime {
        ClockTime::new(11, 27).unwrap_or_default()
    }

    fn ask(&self, _folder: String, _snapshot: String, _question: String) -> SideAnswer {
        let answer = if self.fails { Answer::Failed(NO_ROOM.into()) } else { answered() };
        Box::pin(async move { answer })
    }
}
