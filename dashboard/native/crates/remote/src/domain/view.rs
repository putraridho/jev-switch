//! What the phone page shows: the agents waiting on the person, oldest first, each with what
//! it asks and the little it takes to decide, and the working ones as one line each. Nothing
//! else of a turn (its steps, files or what it said) reaches the phone.

use flashboard_agents::application::monitor::answerable;
use flashboard_agents::domain::agent::{Agent, AgentId, AgentState, Ask, Origin};
use sha2::{Digest, Sha256};

/// Names one question of one agent, so a page showing an older question can't answer a newer
/// one: the hash of the agent and everything it asks.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct AskKey(pub String);

impl AskKey {
    /// The key of what `agent` asks now.
    pub fn of(agent: AgentId, ask: &Ask) -> Self {
        let mut hash = Sha256::new();
        hash.update(agent.0.to_be_bytes());
        let mut field = |text: &str| {
            hash.update((text.len() as u64).to_be_bytes());
            hash.update(text.as_bytes());
        };
        match ask {
            Ask::Approval(approval) => {
                field("approval");
                field(&approval.command);
                field(&approval.explanation);
                field(&approval.policy);
            }
            Ask::Question(question) => {
                field("question");
                field(&question.text);
                question.choices.iter().for_each(|choice| field(choice));
            }
        }
        let digest: [u8; 32] = hash.finalize().into();
        Self(digest.iter().take(8).map(|byte| format!("{byte:02x}")).collect())
    }
}

/// What a waiting agent asks, as the phone shows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PhoneAsk {
    /// A command waiting for approval.
    Approval {
        /// The whole command.
        command: String,
        /// The part of it that destroys or overwrites something.
        destructive: Option<String>,
        /// What it would do and why it had to ask.
        explanation: String,
        /// Why approval is needed ("Auto mode · outside the workspace").
        policy: String,
    },
    /// A question with suggested answers.
    Question {
        /// The question in full.
        text: String,
        /// The suggested answers, the recommended one first.
        choices: Vec<String>,
    },
}

/// One agent waiting on the person.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Waiting {
    /// The agent.
    pub agent: AgentId,
    /// Its question's key.
    pub key: AskKey,
    /// What it works on.
    pub title: String,
    /// The provider ("Codex").
    pub provider: String,
    /// The model ("gpt-5.5").
    pub model: String,
    /// The repository folder's name.
    pub repo: String,
    /// Started in a terminal, which asks there too.
    pub terminal: bool,
    /// Seconds it has waited.
    pub waiting_secs: u64,
    /// Steps taken in this turn.
    pub steps: u32,
    /// What it is doing, in a line or two.
    pub summary: String,
    /// What it asks.
    pub ask: PhoneAsk,
}

/// One working agent, as a line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Working {
    /// What it works on.
    pub title: String,
    /// The provider.
    pub provider: String,
    /// Seconds since its turn started.
    pub elapsed_secs: u64,
}

/// The phone page's whole view.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PhoneView {
    /// The agents waiting, oldest first.
    pub waiting: Vec<Waiting>,
    /// The agents working, longest first.
    pub working: Vec<Working>,
}

impl PhoneView {
    /// The view of `agents`.
    pub fn of(agents: &[&Agent]) -> Self {
        let mut waiting: Vec<Waiting> = agents.iter().filter(|agent| answerable(agent)).filter_map(|agent| waiting(agent)).collect();
        waiting.sort_by(|a, b| b.waiting_secs.cmp(&a.waiting_secs).then(a.agent.cmp(&b.agent)));
        let mut working: Vec<Working> = agents
            .iter()
            .filter(|agent| agent.state == AgentState::Working)
            .map(|agent| Working { title: agent.title.clone(), provider: agent.provider.clone(), elapsed_secs: agent.elapsed_secs })
            .collect();
        working.sort_by_key(|w| std::cmp::Reverse(w.elapsed_secs));
        Self { waiting, working }
    }

    /// Whether `other` differs from this view in more than the clocks (how long each agent
    /// has waited or worked), which move every second and need not wake a phone.
    pub fn moved(&self, other: &Self) -> bool {
        let waits = |view: &Self| view.waiting.iter().map(|w| Waiting { waiting_secs: 0, ..w.clone() }).collect::<Vec<_>>();
        let works = |view: &Self| view.working.iter().map(|w| Working { elapsed_secs: 0, ..w.clone() }).collect::<Vec<_>>();
        waits(self) != waits(other) || works(self) != works(other)
    }

    /// The waiting agent `agent`, if it still waits.
    pub fn waiting_for(&self, agent: AgentId) -> Option<&Waiting> {
        self.waiting.iter().find(|waiting| waiting.agent == agent)
    }
}

fn waiting(agent: &Agent) -> Option<Waiting> {
    let AgentState::WaitingForYou(ask) = &agent.state else {
        return None;
    };
    let shown = match ask {
        Ask::Approval(approval) => PhoneAsk::Approval {
            command: approval.command.clone(),
            destructive: approval.destructive.clone(),
            explanation: approval.explanation.clone(),
            policy: approval.policy.clone(),
        },
        Ask::Question(question) => PhoneAsk::Question { text: question.text.clone(), choices: question.choices.clone() },
    };
    Some(Waiting {
        agent: agent.id,
        key: AskKey::of(agent.id, ask),
        title: agent.title.clone(),
        provider: agent.provider.clone(),
        model: agent.model.clone(),
        repo: agent.repo.clone(),
        terminal: agent.origin == Origin::Terminal,
        waiting_secs: agent.waiting_secs,
        steps: agent.step_count,
        summary: agent.summary.clone(),
        ask: shown,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use flashboard_agents::domain::agent::{Approval, Question};

    pub(crate) fn agent(id: u32, state: AgentState, waiting_secs: u64) -> Agent {
        Agent {
            id: AgentId(id),
            title: format!("agent {id}"),
            provider: "Codex".into(),
            model: "gpt-5.5".into(),
            repo: "lunagraph".into(),
            origin: Origin::Terminal,
            here: false,
            state,
            elapsed_secs: u64::from(id) * 10,
            waiting_secs,
            step_count: 9,
            recent: Vec::new(),
            summary: "Releasing".into(),
            turn: Vec::new(),
        }
    }

    pub(crate) fn approval(command: &str) -> AgentState {
        AgentState::WaitingForYou(Ask::Approval(Approval {
            command: command.into(),
            short: command.into(),
            destructive: None,
            explanation: "Deletes a file".into(),
            policy: "Auto mode".into(),
            can_always: true,
            verb: flashboard_agents::domain::agent::Verb::Run,
        }))
    }

    pub(crate) fn question(text: &str) -> AgentState {
        AgentState::WaitingForYou(Ask::Question(Question { text: text.into(), choices: vec!["Yes".into(), "No".into()], short: text.into(), note: String::new() }))
    }

    #[test]
    fn waiting_agents_come_oldest_first_and_working_ones_as_lines() {
        let (a, b, c) = (agent(1, approval("rm x"), 60), agent(2, question("Release?"), 240), agent(3, AgentState::Working, 0));
        let stopped = agent(4, AgentState::Stopped { reason: "limit".into() }, 0);
        let view = PhoneView::of(&[&a, &b, &c, &stopped]);
        assert_eq!(view.waiting.iter().map(|w| w.agent).collect::<Vec<_>>(), [AgentId(2), AgentId(1)]);
        assert_eq!(view.working, [Working { title: "agent 3".into(), provider: "Codex".into(), elapsed_secs: 30 }]);
        assert!(matches!(&view.waiting[1].ask, PhoneAsk::Approval { command, .. } if command == "rm x"));
    }

    #[test]
    fn the_clocks_alone_dont_move_the_view() {
        let view = |secs| PhoneView::of(&[&agent(1, approval("rm x"), secs)]);
        assert!(!view(10).moved(&view(11)));
        assert!(view(10).moved(&PhoneView::of(&[&agent(1, approval("rm y"), 10)])));
        assert!(view(10).moved(&PhoneView::default()));
    }

    #[test]
    fn a_new_question_has_a_new_key() {
        let ask = |state: AgentState| match state {
            AgentState::WaitingForYou(ask) => ask,
            _ => unreachable!(),
        };
        let first = AskKey::of(AgentId(1), &ask(approval("rm x")));
        assert_eq!(first, AskKey::of(AgentId(1), &ask(approval("rm x"))));
        assert_ne!(first, AskKey::of(AgentId(1), &ask(approval("rm y"))));
        assert_ne!(first, AskKey::of(AgentId(2), &ask(approval("rm x"))));
        assert_eq!(first.0.len(), 16);
    }
}
