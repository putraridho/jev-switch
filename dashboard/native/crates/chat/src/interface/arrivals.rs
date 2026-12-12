//! When each part of the open conversation first showed, so what arrives while you watch
//! (a turn, a step, a status line, the closing line, the working row) rises in once
//! (Motion: "Turn, step, queued rows: rise 6 px + fade, 20 ms stagger"). What was already
//! there when the conversation opened does not move, and a row scrolled back into view does
//! not rise again: the list builds its rows afresh as they scroll, so the time lives here and
//! not in the row's element state.

use std::collections::HashMap;
use std::time::Instant;

use waffle::motion::{Enter, STAGGER};

use super::conversation::ConversationModel;
use crate::domain::transcript::TurnId;

/// One part of the conversation that arrives on its own.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Part {
    /// What you sent.
    Ask(TurnId),
    /// The reply's speaker and first words.
    Reply(TurnId),
    /// Step `n` of the reply.
    Step(TurnId, usize),
    /// The line under a reply that did not finish.
    Status(TurnId),
    /// The closing line under an answer.
    Closing(TurnId),
    /// The working row under the live turn.
    Thinking,
}

/// When each part shown now arrived: `None` for a part that was there when the conversation
/// opened (or when motion is reduced), so it never moves.
#[derive(Debug, Default)]
pub struct Arrivals {
    at: HashMap<Part, Option<Instant>>,
}

impl Arrivals {
    /// Takes in the parts `model` shows. On `fresh` (another conversation, or one laid out
    /// anew) and when `still`, every part counts as already there. Otherwise each part not seen
    /// before arrives `now`, each new one [`STAGGER`] after the one before; parts no longer
    /// shown are forgotten, so the working row rises again on the next turn.
    pub fn note(&mut self, model: &ConversationModel, fresh: bool, still: bool, now: Instant) {
        let shown = parts(model);
        if fresh {
            self.at.clear();
        }
        let mut next = now;
        let mut at = HashMap::with_capacity(shown.len());
        for part in shown {
            let since = match self.at.get(&part) {
                Some(since) => *since,
                None if fresh || still => None,
                None => {
                    let since = next;
                    next += STAGGER;
                    Some(since)
                }
            };
            at.insert(part, since);
        }
        self.at = at;
    }

    /// How far into its rise `part` is at `now` (0..1, linear time), `None` once settled.
    pub fn progress(&self, part: Part, now: Instant) -> Option<f32> {
        Enter::Row.progress(self.at.get(&part).copied().flatten()?, now)
    }

    /// Whether any part is still rising at `now`, so the screen asks for another frame.
    pub fn moving(&self, now: Instant) -> bool {
        self.at.values().flatten().any(|since| Enter::Row.progress(*since, now).is_some())
    }
}

/// The parts `model` shows, top to bottom.
fn parts(model: &ConversationModel) -> Vec<Part> {
    let mut parts = Vec::new();
    for turn in &model.turns {
        parts.push(Part::Ask(turn.id));
        let Some(reply) = &turn.reply else { continue };
        parts.push(Part::Reply(turn.id));
        parts.extend((0..reply.steps.len()).map(|n| Part::Step(turn.id, n)));
        if reply.status.is_some() {
            parts.push(Part::Status(turn.id));
        }
        if reply.closing.is_some() {
            parts.push(Part::Closing(turn.id));
        }
    }
    if model.thinking.is_some() {
        parts.push(Part::Thinking);
    }
    parts
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::infrastructure::fixture::{transcript, ChatScenario};

    fn model(scenario: ChatScenario) -> ConversationModel {
        ConversationModel::build(&transcript(scenario), false, false, &["Claude"], None)
    }

    #[test]
    fn what_was_there_when_the_conversation_opened_never_moves() {
        let now = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.note(&model(ChatScenario::Long), true, false, now);
        assert!(!arrivals.moving(now));
        assert_eq!(arrivals.progress(Part::Ask(model(ChatScenario::Long).turns[0].id), now), None);
    }

    #[test]
    fn what_arrives_later_rises_in_one_after_another_and_settles() {
        let now = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.note(&model(ChatScenario::Empty), true, false, now);
        let long = model(ChatScenario::Long);
        arrivals.note(&long, false, false, now);
        let turn = long.turns[0].id;
        assert_eq!(arrivals.progress(Part::Ask(turn), now), Some(0.0));
        // The reply lands a stagger after the message; until then it waits at the start.
        assert_eq!(arrivals.progress(Part::Reply(turn), now), Some(0.0));
        assert!(arrivals.progress(Part::Ask(turn), now + STAGGER).is_some_and(|p| p > 0.0));
        assert!(arrivals.moving(now));
        // Noting the same model again moves nothing new, and everything settles.
        arrivals.note(&long, false, false, now + Duration::from_millis(50));
        assert!(!arrivals.moving(now + Duration::from_secs(2)));
    }

    #[test]
    fn nothing_moves_when_motion_is_reduced() {
        let now = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.note(&model(ChatScenario::Empty), true, true, now);
        arrivals.note(&model(ChatScenario::Long), false, true, now);
        assert!(!arrivals.moving(now));
    }

    #[test]
    fn the_working_row_rises_again_on_the_next_turn() {
        let now = Instant::now();
        let mut arrivals = Arrivals::default();
        let streaming = model(ChatScenario::Streaming);
        arrivals.note(&streaming, true, false, now);
        assert_eq!(arrivals.progress(Part::Thinking, now), None);
        arrivals.note(&model(ChatScenario::Long), false, false, now);
        arrivals.note(&streaming, false, false, now);
        assert_eq!(arrivals.progress(Part::Thinking, now), Some(0.0));
    }
}
