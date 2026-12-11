//! Which desktop notifications the agents call for ("Notifications & terminal answers" · N1):
//! one per agent that starts waiting on the person, gathered into one when several start
//! waiting within [`GATHER`], one when an agent finishes or stops, and each waiting one taken
//! back once its question is answered anywhere. Pure: the agents and the time come in, the
//! banners to show and withdraw go out.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use flashboard_agents::domain::agent::{Agent, AgentId, AgentState, Ask};
use flashboard_agents::domain::wording;

/// Agents that start waiting this close together share one banner.
pub const GATHER: Duration = Duration::from_secs(3);

/// A banner's identity, to take it back.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BannerKey {
    /// One agent waiting.
    Wait(AgentId),
    /// Several agents waiting, numbered in the order they were shown.
    Waits(u64),
    /// An agent that finished or stopped.
    Finish(AgentId),
}

/// One desktop notification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Banner {
    /// Its identity.
    pub key: BannerKey,
    /// The first line ("Codex is waiting for you").
    pub title: String,
    /// The second ("Run rm -rf ~/.local/opt/… · Release latest main").
    pub body: String,
    /// The agent a click opens in the peek (`None`: the next one waiting).
    pub opens: Option<AgentId>,
}

/// What to do with the desktop's notifications.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Step {
    /// Show this one.
    Show(Banner),
    /// Take this one back (its question was answered).
    Withdraw(BannerKey),
}

/// Which kinds may be shown now: the window is hidden and the switches are on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Allowed {
    /// "When an agent waits for me".
    pub waits: bool,
    /// "When an agent finishes or stops".
    pub finishes: bool,
}

/// A waiting banner on screen and the agents it is about.
#[derive(Clone, Debug)]
struct Shown {
    key: BannerKey,
    agents: Vec<AgentId>,
    at: Instant,
}

/// What the banners remember between looks.
#[derive(Debug, Default)]
pub struct Banners {
    /// What each waiting agent asked at the last look.
    waiting: HashMap<AgentId, String>,
    /// The agents working at the last look.
    working: HashSet<AgentId>,
    /// The waiting banners on screen, oldest first.
    shown: Vec<Shown>,
    /// The number of the next gathered banner.
    next: u64,
}

/// What `ask` asks, in a few words: the same words twice are the same wait.
fn ask_words(ask: &Ask) -> String {
    match ask {
        Ask::Question(question) => question.short.trim().to_owned(),
        Ask::Approval(approval) => format!("{} {}", approval.verb.label(), approval.short.trim()),
    }
}

/// The banner for one agent waiting.
fn wait_banner(agent: &Agent, ask: &Ask) -> Banner {
    let verb = match ask {
        Ask::Question(_) => "asks you",
        Ask::Approval(_) => "is waiting for you",
    };
    Banner { key: BannerKey::Wait(agent.id), title: format!("{} {verb}", agent.provider), body: format!("{} \u{b7} {}", ask_words(ask), agent.title), opens: Some(agent.id) }
}

/// "Codex, Claude and DeepSeek".
fn names(list: &[&str]) -> String {
    match list {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The banner for several agents waiting.
fn waits_banner(n: u64, agents: &[&Agent]) -> Banner {
    let providers: Vec<&str> = agents.iter().map(|agent| agent.provider.as_str()).collect();
    Banner { key: BannerKey::Waits(n), title: waiting_headline(&providers), body: format!("{}. Open Flashboard to answer.", names(&providers)), opens: None }
}

/// "Codex is waiting for you" for one waiting agent's provider, "3 agents are waiting for
/// you" for more: the tray's row and the gathered banner.
pub fn waiting_headline(providers: &[&str]) -> String {
    match providers {
        [one] => format!("{one} is waiting for you"),
        many => format!("{} agents are waiting for you", many.len()),
    }
}

/// The banner for an agent that finished ("Claude finished") or stopped for another reason
/// ("Codex stopped").
pub fn finish_banner(agent: &Agent, reason: &str) -> Banner {
    let reason = reason.trim();
    let (title, body) = if reason == wording::DONE || reason.is_empty() {
        (format!("{} finished", agent.provider), format!("{}. Open Flashboard to see it.", agent.title))
    } else {
        (format!("{} stopped", agent.provider), format!("{} \u{b7} {reason}.", agent.title))
    };
    Banner { key: BannerKey::Finish(agent.id), title, body, opens: Some(agent.id) }
}

impl Banners {
    /// Looks at the agents now and says which banners to show and take back. A wait seen
    /// while banners are not allowed is remembered and never shown later; an agent seen for
    /// the first time stopped is not news.
    pub fn look(&mut self, agents: &[&Agent], allowed: Allowed, now: Instant) -> Vec<Step> {
        let mut steps = Vec::new();
        let waiting: HashMap<AgentId, String> = agents
            .iter()
            .filter_map(|agent| match &agent.state {
                AgentState::WaitingForYou(ask) => Some((agent.id, ask_words(ask))),
                _ => None,
            })
            .collect();
        let ended: HashSet<AgentId> = self.waiting.iter().filter(|(id, words)| waiting.get(id) != Some(words)).map(|(id, _)| *id).collect();
        for shown in &mut self.shown {
            shown.agents.retain(|id| !ended.contains(id));
            if shown.agents.is_empty() {
                steps.push(Step::Withdraw(shown.key));
            }
        }
        self.shown.retain(|shown| !shown.agents.is_empty());
        let fresh: Vec<&Agent> = agents.iter().copied().filter(|agent| waiting.get(&agent.id).is_some_and(|words| self.waiting.get(&agent.id) != Some(words))).collect();
        if allowed.waits && !fresh.is_empty() {
            steps.extend(self.announce(&fresh, agents, now));
        }
        self.waiting = waiting;
        for agent in agents {
            match &agent.state {
                AgentState::Working => {
                    self.working.insert(agent.id);
                }
                AgentState::Stopped { reason } if self.working.remove(&agent.id) && allowed.finishes => steps.push(Step::Show(finish_banner(agent, reason))),
                AgentState::Stopped { .. } | AgentState::WaitingForYou(_) => {
                    self.working.remove(&agent.id);
                }
            }
        }
        self.working.retain(|id| agents.iter().any(|agent| agent.id == *id));
        steps
    }

    /// The banners for `fresh` waits: one each, or one for all of them together with those
    /// shown in the last [`GATHER`].
    fn announce(&mut self, fresh: &[&Agent], agents: &[&Agent], now: Instant) -> Vec<Step> {
        let mut steps = Vec::new();
        let mut gathered: Vec<AgentId> = Vec::new();
        let recent = |shown: &Shown| now.saturating_duration_since(shown.at) < GATHER;
        for shown in self.shown.iter().filter(|shown| recent(shown)) {
            steps.push(Step::Withdraw(shown.key));
            gathered.extend(&shown.agents);
        }
        self.shown.retain(|shown| !recent(shown));
        gathered.extend(fresh.iter().map(|agent| agent.id));
        let banner = match gathered.as_slice() {
            [one] => {
                let agent = fresh.iter().find(|agent| agent.id == *one);
                match agent.map(|agent| (agent, &agent.state)) {
                    Some((agent, AgentState::WaitingForYou(ask))) => wait_banner(agent, ask),
                    _ => return steps,
                }
            }
            many => {
                let about: Vec<&Agent> = many.iter().filter_map(|id| agents.iter().copied().find(|agent| agent.id == *id)).collect();
                self.next += 1;
                waits_banner(self.next, &about)
            }
        };
        self.shown.push(Shown { key: banner.key, agents: gathered, at: now });
        steps.push(Step::Show(banner));
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flashboard_agents::domain::agent::{Approval, Origin, Question};

    fn agent(id: u32, provider: &str, state: AgentState) -> Agent {
        Agent {
            id: AgentId(id),
            title: "Release latest main".into(),
            provider: provider.into(),
            model: String::new(),
            repo: String::new(),
            origin: Origin::Terminal,
            here: false,
            state,
            elapsed_secs: 0,
            waiting_secs: 0,
            step_count: 0,
            recent: Vec::new(),
            summary: String::new(),
            turn: Vec::new(),
        }
    }

    fn approval(short: &str) -> AgentState {
        AgentState::WaitingForYou(Ask::Approval(Approval {
            command: short.into(),
            short: short.into(),
            destructive: None,
            explanation: String::new(),
            policy: String::new(),
            can_always: false,
            verb: flashboard_agents::domain::agent::Verb::Run,
        }))
    }

    fn question(short: &str) -> AgentState {
        AgentState::WaitingForYou(Ask::Question(Question { text: short.into(), choices: Vec::new(), short: short.into(), note: String::new() }))
    }

    const ON: Allowed = Allowed { waits: true, finishes: true };

    fn shown(steps: &[Step]) -> Vec<(BannerKey, String, String)> {
        steps
            .iter()
            .filter_map(|step| match step {
                Step::Show(b) => Some((b.key, b.title.clone(), b.body.clone())),
                Step::Withdraw(_) => None,
            })
            .collect()
    }

    fn withdrawn(steps: &[Step]) -> Vec<BannerKey> {
        steps
            .iter()
            .filter_map(|step| match step {
                Step::Withdraw(key) => Some(*key),
                Step::Show(_) => None,
            })
            .collect()
    }

    #[test]
    fn each_agent_that_starts_waiting_gets_its_own_banner_once() {
        let (mut banners, t0) = (Banners::default(), Instant::now());
        let codex = agent(1, "Codex", approval("rm -rf ~/.local/opt/lunagraph"));
        let steps = banners.look(&[&codex], ON, t0);
        assert_eq!(shown(&steps), [(BannerKey::Wait(AgentId(1)), "Codex is waiting for you".into(), "Run rm -rf ~/.local/opt/lunagraph \u{b7} Release latest main".into())]);
        assert!(banners.look(&[&codex], ON, t0 + GATHER * 2).is_empty(), "once per wait");
        let deepseek = agent(2, "DeepSeek", question("release as 1.41.0?"));
        let steps = banners.look(&[&codex, &deepseek], ON, t0 + GATHER * 3);
        assert_eq!(shown(&steps)[0].1, "DeepSeek asks you");
    }

    #[test]
    fn waits_close_together_share_one_banner() {
        let (mut banners, t0) = (Banners::default(), Instant::now());
        let a = agent(1, "Codex", approval("rm x"));
        let b = agent(2, "Claude", question("ship it?"));
        let c = agent(3, "DeepSeek", question("which branch?"));
        banners.look(&[&a], ON, t0);
        let steps = banners.look(&[&a, &b, &c], ON, t0 + Duration::from_secs(1));
        assert_eq!(withdrawn(&steps), [BannerKey::Wait(AgentId(1))], "the first banner is folded in");
        assert_eq!(shown(&steps), [(BannerKey::Waits(1), "3 agents are waiting for you".into(), "Codex, Claude and DeepSeek. Open Flashboard to answer.".into())]);
    }

    #[test]
    fn the_headline_names_one_and_counts_more() {
        assert_eq!(waiting_headline(&["Codex"]), "Codex is waiting for you");
        assert_eq!(waiting_headline(&["Codex", "Claude"]), "2 agents are waiting for you");
    }

    #[test]
    fn a_wait_answered_anywhere_takes_its_banner_back() {
        let (mut banners, t0) = (Banners::default(), Instant::now());
        banners.look(&[&agent(1, "Codex", approval("rm x"))], ON, t0);
        let steps = banners.look(&[&agent(1, "Codex", AgentState::Working)], ON, t0 + GATHER);
        assert_eq!(withdrawn(&steps), [BannerKey::Wait(AgentId(1))]);
        assert!(shown(&steps).is_empty());
    }

    #[test]
    fn a_gathered_banner_goes_once_every_agent_in_it_is_answered() {
        let (mut banners, t0) = (Banners::default(), Instant::now());
        let (a, b) = (agent(1, "Codex", approval("rm x")), agent(2, "Claude", question("ship?")));
        banners.look(&[&a, &b], ON, t0);
        let working = |id| agent(id, "Codex", AgentState::Working);
        assert!(withdrawn(&banners.look(&[&working(1), &b], ON, t0 + GATHER)).is_empty(), "one is still waiting");
        assert_eq!(withdrawn(&banners.look(&[&working(1), &working(2)], ON, t0 + GATHER)), [BannerKey::Waits(1)]);
    }

    #[test]
    fn a_wait_seen_while_banners_are_off_is_never_shown_later() {
        let (mut banners, t0) = (Banners::default(), Instant::now());
        let a = agent(1, "Codex", approval("rm x"));
        assert!(banners.look(&[&a], Allowed { waits: false, finishes: true }, t0).is_empty());
        assert!(banners.look(&[&a], ON, t0 + GATHER).is_empty());
    }

    #[test]
    fn a_finish_and_a_stop_read_differently_and_only_after_working() {
        let (mut banners, t0) = (Banners::default(), Instant::now());
        let stopped = |id, reason: &str| agent(id, "Codex", AgentState::Stopped { reason: reason.into() });
        assert!(banners.look(&[&stopped(1, wording::DONE)], ON, t0).is_empty(), "never seen working");
        banners.look(&[&agent(1, "Claude", AgentState::Working), &agent(2, "Codex", AgentState::Working)], ON, t0);
        let steps = banners.look(&[&agent(1, "Claude", AgentState::Stopped { reason: wording::DONE.into() }), &stopped(2, wording::FAILED)], ON, t0);
        let titles: Vec<String> = shown(&steps).into_iter().map(|s| s.1).collect();
        assert_eq!(titles, ["Claude finished", "Codex stopped"]);
        assert_eq!(shown(&steps)[1].2, "Release latest main \u{b7} failed.");
        banners.look(&[&agent(3, "Codex", AgentState::Working)], ON, t0);
        assert!(banners.look(&[&stopped(3, wording::DONE)], Allowed { waits: true, finishes: false }, t0).is_empty(), "its switch is off");
    }
}
