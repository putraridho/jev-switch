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

/// Steering a desktop agent. Terminal agents are watch only, so callers never steer them;
/// an implementation may ignore a call for an agent that is not waiting.
pub trait AgentControl {
    /// Answers the agent's question (or adds a note to a decision) with `text`.
    fn answer(&mut self, id: AgentId, text: &str);
    /// Settles the agent's approval, with an optional note for the agent.
    fn decide(&mut self, id: AgentId, decision: Decision, note: &str);
    /// Stops a working agent.
    fn stop(&mut self, id: AgentId);
    /// Runs a stopped agent's turn again with routing on Auto.
    fn retry_on_auto(&mut self, id: AgentId);
}
