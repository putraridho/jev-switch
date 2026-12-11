//! What the monitor needs from outside: where agents come from, and how to steer them.

use crate::domain::agent::{Agent, AgentId};

/// Where the agents come from (the desktop chat service, terminal sessions, or a fixture).
pub trait AgentSource {
    /// Every agent now, in no particular order.
    fn agents(&self) -> Vec<Agent>;

    /// A number that moves whenever [`Self::agents`] would answer differently (a live source
    /// follows its agents off the UI thread). A view polls it, which costs an atomic read,
    /// and calls `agents` only when it moved. A source that changes only when steered keeps
    /// the default.
    fn generation(&self) -> u64 {
        0
    }

    /// What the person left typed in `id`'s composer, which the monitor puts back when it
    /// opens that agent's peek at start. Most sources keep no drafts.
    fn saved_draft(&self, _id: AgentId) -> Option<String> {
        None
    }
}

/// How the person answers an approval.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    /// Run it this once.
    AllowOnce,
    /// Run it, and stop asking for this command.
    AllowAlways,
    /// Do not run it.
    Deny,
}

/// An answer that comes from outside the monitor's own composer (a paired phone).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reply {
    /// Settles an approval, with a note for the agent (maybe empty).
    Decide(Decision, String),
    /// Answers a question.
    Text(String),
}

/// What became of an answer. A terminal agent also asks in its terminal, and the first
/// answer wins, so one sent from here can arrive too late.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Delivered {
    /// It reached the agent (or is waiting for it to take it).
    Sent,
    /// Someone answered first, in the terminal (`in_terminal`) or another window; this one
    /// was not sent.
    AlreadyAnswered {
        /// The terminal answered it.
        in_terminal: bool,
    },
    /// The turn ended before the answer arrived.
    TurnEnded,
}

/// Steering an agent. A terminal agent can only be answered while it waits on the person;
/// an implementation may ignore a call for an agent that is not waiting (and says [`Delivered::Sent`]).
pub trait AgentControl {
    /// Answers the agent's question (or adds a note to a decision) with `text`.
    fn answer(&mut self, id: AgentId, text: &str) -> Delivered;
    /// Settles the agent's approval, with an optional note for the agent.
    fn decide(&mut self, id: AgentId, decision: Decision, note: &str) -> Delivered;
    /// Stops a working agent.
    fn stop(&mut self, id: AgentId);
    /// Runs a stopped agent's turn again with routing on Auto.
    fn retry_on_auto(&mut self, id: AgentId);
}
