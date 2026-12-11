//! What a phone may send, and what became of it. The phone answers only the question it was
//! shown, only the way that question allows: allow once or deny an approval (never "always"),
//! or answer a question.

use flashboard_agents::application::ports::{Decision, Delivered, Reply};
use flashboard_agents::domain::agent::AgentId;

use super::view::{AskKey, PhoneAsk, PhoneView};

/// The longest answer or note a phone may send, in characters.
pub const TEXT_MAX: usize = 4_000;

/// What the person chose on the phone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PhoneReply {
    /// Run the command this once.
    AllowOnce,
    /// Don't run it, with an optional note for the agent.
    Deny {
        /// The note ("move it to /tmp"), maybe empty.
        note: String,
    },
    /// An answer to a question: a suggested one or the person's own.
    Answer {
        /// The answer.
        text: String,
    },
}

/// An answer from a phone, to the question it was shown.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhoneAnswer {
    /// The agent.
    pub agent: AgentId,
    /// The question it answers.
    pub key: AskKey,
    /// The answer.
    pub reply: PhoneReply,
}

/// What became of a phone's answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// It reached the agent.
    Sent,
    /// The terminal answered first; this one was not sent.
    AnsweredInTerminal,
    /// Flashboard or another phone answered first; this one was not sent.
    AnsweredElsewhere,
    /// The turn ended before it arrived.
    TurnEnded,
    /// The answer doesn't fit the question (a deny for a question, an empty answer, too long).
    Refused,
}

impl Outcome {
    /// The outcome of an answer the agents monitor delivered.
    pub fn of(delivered: Delivered) -> Self {
        match delivered {
            Delivered::Sent => Self::Sent,
            Delivered::AlreadyAnswered { in_terminal: true } => Self::AnsweredInTerminal,
            Delivered::AlreadyAnswered { in_terminal: false } => Self::AnsweredElsewhere,
            Delivered::TurnEnded => Self::TurnEnded,
        }
    }
}

/// What to send the agents monitor for `answer`, checked against what waits now (`view`); the
/// outcome to report instead when it is no longer waited for or doesn't fit.
pub fn resolve(view: &PhoneView, answer: &PhoneAnswer) -> Result<(AgentId, Reply), Outcome> {
    let Some(waiting) = view.waiting_for(answer.agent).filter(|waiting| waiting.key == answer.key) else {
        return Err(Outcome::AnsweredElsewhere);
    };
    let fits = |text: &str| text.chars().count() <= TEXT_MAX;
    let reply = match (&waiting.ask, &answer.reply) {
        (PhoneAsk::Approval { .. }, PhoneReply::AllowOnce) => Reply::Decide(Decision::AllowOnce, String::new()),
        (PhoneAsk::Approval { .. }, PhoneReply::Deny { note }) if fits(note) => Reply::Decide(Decision::Deny, note.trim().to_owned()),
        (PhoneAsk::Question { .. }, PhoneReply::Answer { text }) if fits(text) && !text.trim().is_empty() => Reply::Text(text.trim().to_owned()),
        _ => return Err(Outcome::Refused),
    };
    Ok((answer.agent, reply))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::view::tests::{agent, approval, question};

    fn view() -> PhoneView {
        PhoneView::of(&[&agent(1, approval("rm x"), 10), &agent(2, question("Release?"), 5)])
    }

    fn answer(id: u32, reply: PhoneReply) -> PhoneAnswer {
        let view = view();
        let key = view.waiting_for(AgentId(id)).map(|w| w.key.clone()).unwrap_or(AskKey(String::new()));
        PhoneAnswer { agent: AgentId(id), key, reply }
    }

    #[test]
    fn an_approval_takes_allow_once_or_deny_with_a_note() {
        assert_eq!(resolve(&view(), &answer(1, PhoneReply::AllowOnce)), Ok((AgentId(1), Reply::Decide(Decision::AllowOnce, String::new()))));
        assert_eq!(resolve(&view(), &answer(1, PhoneReply::Deny { note: " tmp ".into() })), Ok((AgentId(1), Reply::Decide(Decision::Deny, "tmp".into()))));
        assert_eq!(resolve(&view(), &answer(1, PhoneReply::Answer { text: "yes".into() })), Err(Outcome::Refused));
    }

    #[test]
    fn a_question_takes_a_written_answer() {
        assert_eq!(resolve(&view(), &answer(2, PhoneReply::Answer { text: "Yes".into() })), Ok((AgentId(2), Reply::Text("Yes".into()))));
        assert_eq!(resolve(&view(), &answer(2, PhoneReply::Answer { text: "  ".into() })), Err(Outcome::Refused));
        assert_eq!(resolve(&view(), &answer(2, PhoneReply::Answer { text: "x".repeat(TEXT_MAX + 1) })), Err(Outcome::Refused));
        assert_eq!(resolve(&view(), &answer(2, PhoneReply::AllowOnce)), Err(Outcome::Refused));
    }

    #[test]
    fn a_stale_page_cant_answer_a_newer_question() {
        let mut stale = answer(1, PhoneReply::AllowOnce);
        stale.key = AskKey("0000000000000000".into());
        assert_eq!(resolve(&view(), &stale), Err(Outcome::AnsweredElsewhere));
        assert_eq!(resolve(&view(), &answer(9, PhoneReply::AllowOnce)), Err(Outcome::AnsweredElsewhere));
    }
}
