//! The rules of the monitor that belong to no single agent: the order and groups of the
//! rail, the counts in the header, the step dots, and how elapsed time is written.

use super::agent::{Agent, AgentId, AgentState, Ask, StepResult, Verb};

/// The most step dots a card shows (spec: "6 × 6 · gap 3 · max 12").
pub const MAX_DOTS: usize = 12;

/// The most background agents that run at once (spec: `BACKGROUND_MAX`).
pub const BACKGROUND_MAX: usize = 8;

/// A group of the rail, declared (and so ordered) as the rail shows them.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Group {
    /// Agents that ask the person something.
    WaitingForYou,
    /// Agents running a step (terminal agents included).
    Working,
    /// Agents that exited or errored.
    Stopped,
}

impl Group {
    /// Every group, in rail order.
    pub const ALL: [Group; 3] = [Group::WaitingForYou, Group::Working, Group::Stopped];

    /// The label above the group.
    pub fn label(self) -> &'static str {
        match self {
            Self::WaitingForYou => "Waiting for you",
            Self::Working => "Working",
            Self::Stopped => "Stopped",
        }
    }

    /// The group an agent in `state` belongs to.
    pub fn of(state: &AgentState) -> Self {
        match state {
            AgentState::WaitingForYou(_) => Self::WaitingForYou,
            AgentState::Working => Self::Working,
            AgentState::Stopped { .. } => Self::Stopped,
        }
    }
}

/// The agents in rail order: waiting (oldest wait first), then working, then stopped.
/// Within working and stopped, the order they arrived in is kept.
pub fn rail_order(agents: &[Agent]) -> Vec<&Agent> {
    let mut ordered: Vec<&Agent> = agents.iter().collect();
    ordered.sort_by(|a, b| {
        Group::of(&a.state).cmp(&Group::of(&b.state)).then_with(|| {
            if a.state.is_waiting() && b.state.is_waiting() {
                b.waiting_secs.cmp(&a.waiting_secs)
            } else {
                std::cmp::Ordering::Equal
            }
        })
    });
    ordered
}

/// The agents in board order: the rail's groups, each oldest first (the longest wait, the
/// longest run), as frames 02 and 05 lay the cards out.
pub fn board_order(agents: &[Agent]) -> Vec<&Agent> {
    let mut ordered = rail_order(agents);
    let age = |agent: &Agent| if agent.state.is_waiting() { agent.waiting_secs } else { agent.elapsed_secs };
    // Stable: equal ages keep the rail's order.
    ordered.sort_by(|a, b| Group::of(&a.state).cmp(&Group::of(&b.state)).then_with(|| age(b).cmp(&age(a))));
    ordered
}

/// How many agents are in each group.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Counts {
    /// Waiting for the person.
    pub waiting: usize,
    /// Working.
    pub working: usize,
    /// Stopped short: failed, refused or stopped by the person.
    pub stopped: usize,
    /// Finished well (in the Stopped group, counted apart).
    pub done: usize,
}

impl Counts {
    /// Counts `agents` by group.
    pub fn of(agents: &[Agent]) -> Self {
        agents.iter().fold(Self::default(), |mut counts, agent| {
            match Group::of(&agent.state) {
                Group::WaitingForYou => counts.waiting += 1,
                Group::Working => counts.working += 1,
                Group::Stopped if agent.state.is_done() => counts.done += 1,
                Group::Stopped => counts.stopped += 1,
            }
            counts
        })
    }

    /// Every agent, live, stopped or done.
    pub fn live(self) -> usize {
        self.waiting + self.working + self.stopped + self.done
    }

    /// The board's head line: "3 live · 1 waiting for you · 1 working · 1 done", leaving out
    /// the stopped and done counts while they are 0.
    pub fn words(self) -> String {
        let mut words = format!("{} live · {} waiting for you · {} working", self.live(), self.waiting, self.working);
        if self.stopped > 0 {
            words.push_str(&format!(" · {} stopped", self.stopped));
        }
        if self.done > 0 {
            words.push_str(&format!(" · {} done", self.done));
        }
        words
    }

    /// The count in `group`.
    pub fn in_group(self, group: Group) -> usize {
        match group {
            Group::WaitingForYou => self.waiting,
            Group::Working => self.working,
            Group::Stopped => self.stopped + self.done,
        }
    }
}

/// The waiting agent `Ctrl J` opens next: the oldest wait that is not `current`, or, when
/// `current` is the only one waiting, `None`.
pub fn next_waiting(agents: &[Agent], current: Option<AgentId>) -> Option<AgentId> {
    rail_order(agents)
        .into_iter()
        .filter(|agent| agent.state.is_waiting())
        .map(|agent| agent.id)
        .find(|id| Some(*id) != current)
}

/// One step dot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dot {
    /// A step that finished (ink).
    Done,
    /// The step that waits on the person (decide).
    Waiting,
    /// The step that failed (alert).
    Failed,
    /// The step that runs now and has not finished (a hollow ring).
    NotReached,
}

/// The dots for an agent with `step_count` steps in `state`: one per step, at most
/// [`MAX_DOTS`], the last of them showing where the turn is now.
pub fn step_dots(step_count: u32, state: &AgentState) -> Vec<Dot> {
    let count = usize::try_from(step_count).unwrap_or(MAX_DOTS).clamp(1, MAX_DOTS);
    let last = match state {
        AgentState::WaitingForYou(_) => Dot::Waiting,
        AgentState::Working => Dot::NotReached,
        AgentState::Stopped { .. } if state.is_done() => Dot::Done,
        AgentState::Stopped { .. } => Dot::Failed,
    };
    let mut dots = vec![Dot::Done; count - 1];
    dots.push(last);
    dots
}

/// Elapsed time in the short form the rail and cards use: "45s", "9m", "1h 5m".
pub fn short_elapsed(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs / 60),
        _ => match (secs / 3600, secs % 3600 / 60) {
            (hours, 0) => format!("{hours}h"),
            (hours, minutes) => format!("{hours}h {minutes}m"),
        },
    }
}

/// Elapsed time in the long form the peek uses: "41s", "6m 41s", "1h 5m".
pub fn long_elapsed(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m {}s", secs / 60, secs % 60),
        _ => short_elapsed(secs),
    }
}

/// `words` with its first letter in capitals ("wants to edit a file" → "Wants to edit a file").
pub fn capitalized(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// What the peek bar says beside its mark, and what a card's status line says.
pub fn status_words(state: &AgentState) -> &'static str {
    match state {
        AgentState::WaitingForYou(Ask::Question(_)) => "Asks you",
        AgentState::WaitingForYou(Ask::Approval(_)) => "Waiting for you",
        AgentState::Working => "Working",
        AgentState::Stopped { .. } if state.is_done() => "Done",
        AgentState::Stopped { .. } => "Stopped",
    }
}

/// The rail row's third line: what the agent is doing, in a few words.
pub fn activity(agent: &Agent) -> String {
    match &agent.state {
        AgentState::WaitingForYou(Ask::Question(question)) => format!("asks: {}", question.short),
        AgentState::WaitingForYou(Ask::Approval(approval)) => {
            format!("wants to {} {}", approval.verb.label().to_lowercase(), approval.short)
        }
        AgentState::Stopped { reason } => reason.clone(),
        AgentState::Working => match agent.recent.last() {
            Some(step) if step.verb == Verb::Run => format!("$ {}", step.detail),
            Some(step) => step.detail.clone(),
            None => agent.summary.clone(),
        },
    }
}

/// The most step rows a board card shows.
pub const CARD_ROWS: usize = 3;

/// One of a board card's last-step rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CardRow {
    /// The command or line, in mono.
    pub text: String,
    /// How it ended, which also colours the text when it waits or failed.
    pub result: StepResult,
}

/// A board card's rows: its latest actions, then what it waits on or why it stopped.
pub fn card_rows(agent: &Agent) -> Vec<CardRow> {
    let last = match &agent.state {
        AgentState::WaitingForYou(Ask::Question(question)) => Some(CardRow {
            text: format!("asks: {}", question.short),
            result: StepResult::Waiting,
        }),
        AgentState::WaitingForYou(Ask::Approval(approval)) => Some(CardRow {
            text: approval.short.clone(),
            result: StepResult::Waiting,
        }),
        AgentState::Stopped { reason } => Some(CardRow {
            text: reason.clone(),
            result: if agent.state.is_done() { StepResult::Done } else { StepResult::Failed },
        }),
        AgentState::Working => None,
    };
    let room = CARD_ROWS - usize::from(last.is_some());
    let skip = agent.recent.len().saturating_sub(room);
    agent
        .recent
        .iter()
        .skip(skip)
        .map(|step| CardRow {
            text: step.detail.clone(),
            result: step.result,
        })
        .chain(last)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::agent::{Approval, Origin, Question};

    fn agent(id: u32, state: AgentState, waiting_secs: u64) -> Agent {
        Agent {
            id: AgentId(id),
            title: format!("agent {id}"),
            provider: "Claude".into(),
            model: "Sonnet 5.5".into(),
            repo: "jev-router".into(),
            origin: Origin::Desktop,
            here: false,
            state,
            elapsed_secs: 0,
            waiting_secs,
            step_count: 3,
            recent: Vec::new(),
            summary: String::new(),
            turn: Vec::new(),
        }
    }

    fn question() -> AgentState {
        AgentState::WaitingForYou(Ask::Question(Question {
            text: "Ship it?".into(),
            choices: vec!["Yes".into()],
            short: "ship it?".into(),
            note: String::new(),
        }))
    }

    fn approval() -> AgentState {
        AgentState::WaitingForYou(Ask::Approval(Approval {
            command: "rm -rf build".into(),
            short: "rm -rf build".into(),
            destructive: Some("rm -rf build".into()),
            explanation: String::new(),
            policy: String::new(),
            can_always: true,
            verb: Verb::Run,
        }))
    }

    fn stopped() -> AgentState {
        AgentState::Stopped {
            reason: "limit".into(),
        }
    }

    #[test]
    fn a_turn_that_finished_well_is_done_not_a_failure() {
        let done = AgentState::Stopped { reason: crate::domain::wording::DONE.into() };
        let agents = vec![agent(1, done.clone(), 0), agent(2, stopped(), 0), agent(3, AgentState::Working, 0)];
        let counts = Counts::of(&agents);
        assert_eq!((counts.done, counts.stopped, counts.live()), (1, 1, 3));
        assert_eq!(counts.words(), "3 live · 0 waiting for you · 1 working · 1 stopped · 1 done");
        assert_eq!(Counts::of(&agents[..1]).words(), "1 live · 0 waiting for you · 0 working · 1 done");
        assert_eq!(status_words(&done), "Done");
        assert_eq!(step_dots(2, &done), vec![Dot::Done, Dot::Done]);
        assert_eq!(card_rows(&agents[0]).last().map(|row| row.result), Some(StepResult::Done));
        assert_eq!(card_rows(&agents[1]).last().map(|row| row.result), Some(StepResult::Failed));
    }

    #[test]
    fn rail_puts_the_oldest_wait_first_then_working_then_stopped() {
        let agents = vec![
            agent(1, stopped(), 0),
            agent(2, AgentState::Working, 0),
            agent(3, question(), 120),
            agent(4, approval(), 540),
            agent(5, AgentState::Working, 0),
        ];
        let ids: Vec<u32> = rail_order(&agents).iter().map(|a| a.id.0).collect();
        assert_eq!(ids, vec![4, 3, 2, 5, 1]);
    }

    #[test]
    fn the_board_puts_the_longest_run_first_in_each_group() {
        let mut long = agent(2, AgentState::Working, 0);
        long.elapsed_secs = 1980;
        let mut short = agent(5, AgentState::Working, 0);
        short.elapsed_secs = 840;
        let agents = vec![agent(1, stopped(), 0), short, agent(3, question(), 120), long, agent(4, approval(), 540)];
        let ids: Vec<u32> = board_order(&agents).iter().map(|a| a.id.0).collect();
        assert_eq!(ids, vec![4, 3, 2, 5, 1]);
    }

    #[test]
    fn next_waiting_skips_the_one_open_and_ends_when_none_is_left() {
        let agents = vec![agent(3, question(), 120), agent(4, approval(), 540)];
        assert_eq!(next_waiting(&agents, None), Some(AgentId(4)));
        assert_eq!(next_waiting(&agents, Some(AgentId(4))), Some(AgentId(3)));
        let one = vec![agent(4, approval(), 540)];
        assert_eq!(next_waiting(&one, Some(AgentId(4))), None);
    }

    #[test]
    fn counts_add_up_to_live() {
        let agents = vec![
            agent(1, stopped(), 0),
            agent(2, AgentState::Working, 0),
            agent(3, question(), 1),
        ];
        let counts = Counts::of(&agents);
        assert_eq!((counts.waiting, counts.working, counts.stopped), (1, 1, 1));
        assert_eq!(counts.live(), 3);
    }

    #[test]
    fn dots_cap_at_twelve_and_end_on_the_state() {
        let dots = step_dots(41, &question());
        assert_eq!(dots.len(), MAX_DOTS);
        assert_eq!(dots.last(), Some(&Dot::Waiting));
        assert!(dots[..MAX_DOTS - 1].iter().all(|d| *d == Dot::Done));
        assert_eq!(step_dots(6, &AgentState::Working).last(), Some(&Dot::NotReached));
        assert_eq!(step_dots(4, &stopped()), vec![Dot::Done, Dot::Done, Dot::Done, Dot::Failed]);
        assert_eq!(step_dots(0, &AgentState::Working), vec![Dot::NotReached]);
    }

    #[test]
    fn elapsed_reads_like_the_design() {
        assert_eq!(short_elapsed(540), "9m");
        assert_eq!(short_elapsed(45), "45s");
        assert_eq!(short_elapsed(3900), "1h 5m");
        assert_eq!(short_elapsed(7200), "2h");
        assert_eq!(long_elapsed(401), "6m 41s");
        assert_eq!(long_elapsed(552), "9m 12s");
    }

    #[test]
    fn activity_says_what_it_waits_on() {
        assert_eq!(activity(&agent(1, question(), 0)), "asks: ship it?");
        assert_eq!(activity(&agent(1, approval(), 0)), "wants to run rm -rf build");
        assert_eq!(activity(&agent(1, stopped(), 0)), "limit");
    }
}
