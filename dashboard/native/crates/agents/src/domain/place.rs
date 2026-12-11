//! An agent as a place to go to: the line the command palette lists it with.

use super::agent::{Agent, AgentId, AgentState, Ask};
use super::board::short_elapsed;

/// An agent in the palette: its name, where it is and what it waits on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Place {
    /// Which agent.
    pub id: AgentId,
    /// What it works on.
    pub title: String,
    /// "DeepSeek · jev-router · asks: release as 1.41.0?" or "Claude · jev-router · working 4m".
    pub meta: String,
    /// Whether it waits on the person.
    pub waiting: bool,
}

impl Place {
    /// The palette's line for `agent`.
    pub fn of(agent: &Agent) -> Self {
        let state = match &agent.state {
            AgentState::WaitingForYou(Ask::Question(question)) => format!("asks: {}", question.text),
            AgentState::WaitingForYou(Ask::Approval(approval)) => format!("wants to run {}", approval.short),
            AgentState::Working => format!("working {}", short_elapsed(agent.elapsed_secs)),
            AgentState::Stopped { .. } if agent.state.is_done() => "done".to_owned(),
            AgentState::Stopped { reason } => format!("stopped · {reason}"),
        };
        Self { id: agent.id, title: agent.title.clone(), meta: format!("{} · {} · {state}", agent.provider, agent.repo), waiting: agent.state.is_waiting() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::fixture::design_agents;

    #[test]
    fn a_waiting_agent_says_what_it_waits_on_and_a_working_one_how_long() {
        let places: Vec<Place> = design_agents().iter().map(Place::of).collect();
        let waiting = places.iter().find(|p| p.waiting).expect("a waiting agent");
        assert!(waiting.meta.contains("asks: ") || waiting.meta.contains("wants to run "), "{}", waiting.meta);
        let working = places.iter().find(|p| !p.waiting && p.meta.contains("working ")).expect("a working agent");
        assert!(working.meta.matches(" · ").count() >= 2, "{}", working.meta);
    }
}
