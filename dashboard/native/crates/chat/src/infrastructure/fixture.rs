//! The design's sample conversation, sessions and attachments: what the Chat frames draw
//! ("Conversation", "Long turn", "Empty", "Streaming", "Approval"), behind the same ports the
//! live gateway will implement. Sending, stopping and approving change the sample as the
//! real thing would, so the screen can be driven without an account.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::application::ports::{
    Approve, Changed, ConversationFeed, ChatPorts, Decision, Draft, Room, SendAnswer, Sender, Sessions, Stop,
};
use crate::domain::room::{FileChange, Footprint, ProviderRoom};
use crate::domain::sessions::{Day, Session};
use crate::domain::transcript::{
    ClockTime, Command, CommandState, Message, Outcome, PlanShare, Reading, Reply, ReplyState, Route, SessionHead,
    SessionId, Step, Transcript, Turn, TurnId,
};

/// Which of the design's Chat frames the sample draws.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ChatScenario {
    /// "Conversation": the dark-mode toggle, answered.
    #[default]
    Conversation,
    /// "Long turn": the strict PR review, answered at length.
    Long,
    /// "Empty": a new session, the welcome.
    Empty,
    /// "Streaming": the PR review while Codex reads.
    Streaming,
    /// "Approval": the dark-mode toggle waiting to run its tests.
    Approval,
}

impl ChatScenario {
    /// Every scenario with its name on the command line.
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Conversation, "conversation"),
        (Self::Long, "long"),
        (Self::Empty, "empty"),
        (Self::Streaming, "streaming"),
        (Self::Approval, "approval"),
    ];

    /// Reads a name from [`Self::ALL`].
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(scenario, _)| *scenario)
    }
}

const fn at(hour: u8, minute: u8) -> ClockTime {
    match ClockTime::new(hour, minute) {
        Some(time) => time,
        None => panic!("a sample time out of range"),
    }
}

/// The dark-mode session's id; the PR review's.
const DARK_MODE: SessionId = SessionId(2);
const PR_REVIEW: SessionId = SessionId(1);
const NEW: SessionId = SessionId(9);

fn route(provider: &str, model: &str, why: &str) -> Step {
    Step::Route(Route { provider: provider.into(), model: model.into(), why: why.into() })
}

fn run(line: &str, state: CommandState) -> Step {
    Step::Run(Command { line: line.into(), state })
}

fn exited(code: i32, millis: u64) -> CommandState {
    CommandState::Exited { code, took: Duration::from_millis(millis) }
}

fn dark_mode(waiting: bool) -> Transcript {
    let head = SessionHead { id: DARK_MODE, title: Some("Dark-mode toggle in Settings".into()), started: Some(at(14, 18)), folder: "~/src/jev-switch".into() };
    let tests = if waiting { CommandState::WaitingForYou } else { exited(0, 1400) };
    let steps = vec![
        route("Claude", "Sonnet 5.5", "feature change · 88% sure"),
        Step::Read(Reading { files: 2, searches: 1, commands: 0, reading: 0, failed: 0 }),
        Step::Edit { path: "src/screens/Settings.svelte".into(), added: 14, removed: 2 },
        run("pnpm test --filter settings", tests),
    ];
    let (body, state) = if waiting {
        (String::new(), ReplyState::Streaming { thought: None, elapsed: Duration::from_secs(18) })
    } else {
        (
            "Settings now has a Theme control with System, Light and Dark. It writes to the existing settings store, so the choice survives restarts, and System follows your OS. I ran the settings tests: all 12 pass.".to_owned(),
            ReplyState::Done(Outcome::Answered {
                worked: Duration::from_secs(42),
                plan: Some(PlanShare { percent: 2, provider: "Claude".into(), window: "5-hour".into() }),
                thoughts: 3,
            }),
        )
    };
    let reply = Reply { provider: "Claude".into(), model: "Sonnet 5.5".into(), at: at(14, 18), steps, body, state, suggestions: Vec::new() };
    let ask = Message { text: "Add a dark-mode toggle to the Settings page and explain what you changed.".into(), at: at(14, 18) };
    Transcript::with_turns(head, vec![Turn { id: TurnId(1), ask, reply: Some(reply) }])
}

/// The PR review's answer, Markdown-lite: `code`, _path_, **heading**, numbered items.
const REVIEW: &str = "PR 2598 adds the team model control to the owner settings. Two UX bugs and three consistency issues; nothing blocks the data side.

**Bugs**
1. `DisableAIModelModal` stays open after confirm. `onConfirmationRequired` resolves but the modal is never hidden, so the next `NiceModal.show` reuses the stale count. _owner-team-model-section.tsx_
2. `handleDropdownOpenChange` returns early while `busyRef` is set, so the dropdown cannot reopen during `refreshLatestModels`. _use-model-selector.ts_

**Consistency**
3. The section spinner is 16 px; the other owner settings use the 20 px `Spinner`.
4. `ChatAgentModelSelector` silently swaps an unavailable model for the first one; elsewhere a warning is shown. _chat-agent-model-selector.tsx_
5. The confirm button says “OK”; the other team modals say “Disable”.

Want me to post these as review comments on the PR?";

fn pr_review(streaming: bool) -> Transcript {
    let head = SessionHead { id: PR_REVIEW, title: Some("Strict review of PR 2598".into()), started: Some(at(11, 24)), folder: "~/Playground/jitera-frontend-core".into() };
    let ask = Message { text: "Please strictly review this PR, esp. the UI/UX consistency _github.com/Jitera-Product/jitera-frontend-core/pull/2598_".into(), at: at(11, 24) };
    let routed = route("Codex", "gpt-6.1-sol", "review · first turn");
    let reply = if streaming {
        Reply {
            provider: "Codex".into(),
            model: "gpt-6.1-sol".into(),
            at: at(11, 24),
            steps: vec![routed, Step::Read(Reading { files: 6, searches: 1, commands: 1, reading: 1, failed: 0 })],
            body: String::new(),
            state: ReplyState::Streaming {
                thought: Some("Checking whether the modal closes after onConfirmationRequired resolves…".into()),
                elapsed: Duration::from_secs(152),
            },
            suggestions: Vec::new(),
        }
    } else {
        Reply {
            provider: "Codex".into(),
            model: "gpt-6.1-sol".into(),
            at: at(11, 27),
            steps: vec![
                routed,
                Step::Read(Reading { files: 9, searches: 1, commands: 1, reading: 0, failed: 0 }),
                run("pnpm tsc --noEmit -p tsconfig.json", exited(2, 31_000)),
                run("pnpm test owner-team", exited(0, 48_000)),
            ],
            body: REVIEW.to_owned(),
            state: ReplyState::Done(Outcome::Answered {
                worked: Duration::from_secs(184),
                plan: Some(PlanShare { percent: 2, provider: "Codex".into(), window: "5-hour".into() }),
                thoughts: 8,
            }),
            suggestions: vec!["Yes, post them".into()],
        }
    };
    Transcript::with_turns(head, vec![Turn { id: TurnId(1), ask, reply: Some(reply) }])
}

/// The scenario's transcript.
pub fn transcript(scenario: ChatScenario) -> Transcript {
    match scenario {
        ChatScenario::Conversation => dark_mode(false),
        ChatScenario::Approval => dark_mode(true),
        ChatScenario::Long => pr_review(false),
        ChatScenario::Streaming => pr_review(true),
        ChatScenario::Empty => Transcript::new(SessionHead { id: NEW, title: None, started: None, folder: "~/src/jev-switch".into() }),
    }
}

/// The day the samples call today.
pub const TODAY: Day = 20_432;

/// The design's session list.
pub fn sessions() -> Vec<Session> {
    let entry = |id: u64, title: &str, provider: &str, folder: &str, days_ago: Day| Session {
        id: SessionId(id),
        title: Some(title.into()),
        first_message: title.into(),
        providers: vec![provider.into()],
        folder: folder.into(),
        last_active: TODAY - days_ago,
        pinned: false,
        archived: false,
        from_terminal: false,
    };
    vec![
        entry(1, "Strict review of PR 2598", "Codex", "jitera-frontend-core", 0),
        entry(2, "Dark-mode toggle in Settings", "Claude", "jev-switch", 0),
        entry(3, "Why is Antigravity cold-starting?", "Antigravity", "jev-switch", 0),
        entry(4, "Router weights for refactors", "Codex", "jev-switch", 1),
        entry(5, "Fix flaky watch test on macOS", "Claude", "jev-switch", 1),
        entry(6, "Explain the usage-io crate", "DeepSeek", "usage-io", 3),
        entry(7, "Release notes for 1.15", "Claude", "jev-switch", 5),
        entry(8, "Port the gateway to axum 0.9", "Codex", "gateway", 12),
    ]
}

/// The design's samples behind Chat's ports. Clones share one transcript.
#[derive(Clone)]
pub struct DesignChat {
    transcript: Rc<RefCell<Arc<Transcript>>>,
}

impl DesignChat {
    /// The samples, drawing `scenario`.
    pub fn new(scenario: ChatScenario) -> Self {
        Self { transcript: Rc::new(RefCell::new(Arc::new(transcript(scenario)))) }
    }

    fn change(&self, edit: impl FnOnce(&mut Transcript)) {
        let mut shared = self.transcript.borrow_mut();
        edit(Arc::make_mut(&mut shared));
    }
}

impl DesignChat {
    /// Every port, over these samples.
    pub fn ports(&self) -> ChatPorts {
        ChatPorts {
            feed: Box::new(self.clone()),
            send: Rc::new(self.clone()),
            stop: Rc::new(self.clone()),
            approve: Rc::new(self.clone()),
            sessions: Rc::new(self.clone()),
            room: Box::new(self.clone()),
        }
    }
}

impl Room for DesignChat {
    /// The design's: Claude, Codex and Antigravity have room; DeepSeek and Grok are not
    /// signed in.
    fn providers(&self) -> Vec<ProviderRoom> {
        let row = |name: &str, line: &str, used: Option<u8>| ProviderRoom { name: name.into(), line: line.into(), used };
        vec![
            row("Claude", "Max 5x · 5-hour · 2h 10m", Some(64)),
            row("Codex", "Plus · 5-hour · 3h 40m", Some(31)),
            row("Antigravity", "Free · daily · to midnight", Some(18)),
            row("DeepSeek", "Not signed in", None),
            row("Grok", "Not signed in", None),
        ]
    }

    fn warn_at(&self) -> u8 {
        80
    }

    /// The dark-mode session's two files; the other sessions changed nothing yet.
    fn footprint(&self) -> Footprint {
        if self.transcript.borrow().head().id != DARK_MODE {
            return Footprint::default();
        }
        let file = |path: &str, added: u32, removed: u32| FileChange { path: path.into(), added, removed };
        Footprint {
            changes: vec![file("screens/Settings.svelte", 14, 2), file("stores/settings.svelte.ts", 6, 0)],
            tokens_in: 4212,
            tokens_out: 612,
        }
    }
}

impl ConversationFeed for DesignChat {
    fn transcript(&self) -> Arc<Transcript> {
        Arc::clone(&self.transcript.borrow())
    }

    /// The samples never change on their own.
    fn changed(&self) -> Changed {
        Box::pin(std::future::pending())
    }
}

impl Sender for DesignChat {
    /// The sample keeps the message (started, or queued behind a live turn); nothing answers.
    fn send(&self, _: SessionId, draft: Draft) -> SendAnswer {
        let at = self.transcript.borrow().turns().last().map(|turn| turn.ask.at).unwrap_or_default();
        self.change(|transcript| {
            transcript.send(Message { text: draft.text, at });
        });
        Box::pin(std::future::ready(Ok(())))
    }
}

impl Stop for DesignChat {
    fn stop(&self, _: SessionId) {
        let elapsed = self.transcript.borrow().live().and_then(|turn| turn.reply.as_ref()).map(|reply| match reply.state {
            ReplyState::Streaming { elapsed, .. } => (elapsed, reply.at),
            ReplyState::Done(_) => (Duration::ZERO, reply.at),
        });
        if let Some((worked, now)) = elapsed {
            self.change(|transcript| {
                // Refused only when nothing is live, which was just checked.
                let _ = transcript.stop(worked, now);
            });
        }
    }
}

impl Approve for DesignChat {
    /// Allowing runs the command (it passes, as in the design); denying ends the turn.
    fn decide(&self, _: SessionId, decision: Decision) {
        self.change(|transcript| {
            let Some(waiting) = transcript.live().and_then(|turn| turn.reply.as_ref()).and_then(Reply::waiting_command).cloned() else {
                return;
            };
            let now = transcript.live().and_then(|turn| turn.reply.as_ref()).map(|reply| reply.at).unwrap_or_default();
            let event = match decision {
                Decision::AllowOnce | Decision::AlwaysAllow => {
                    crate::domain::transcript::Event::StepChanged(Step::Run(Command { state: exited(0, 1400), ..waiting }))
                }
                Decision::Deny => crate::domain::transcript::Event::Finished(Outcome::Stopped { worked: Duration::from_secs(18) }),
            };
            let _ = transcript.apply(event, now);
        });
    }
}

impl Sessions for DesignChat {
    fn list(&self) -> Vec<Session> {
        sessions()
    }

    fn today(&self) -> Day {
        TODAY
    }

    /// The sample has one conversation per scenario; opening another keeps it.
    fn open(&self, _: SessionId) {}

    fn create(&self) -> SessionId {
        *self.transcript.borrow_mut() = Arc::new(transcript(ChatScenario::Empty));
        NEW
    }

    fn changed(&self) -> Changed {
        Box::pin(std::future::pending())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::Mode;

    #[test]
    fn every_scenario_draws_its_frame() {
        assert!(transcript(ChatScenario::Empty).is_empty());
        let conversation = transcript(ChatScenario::Conversation);
        assert_eq!(conversation.title(), "Dark-mode toggle in Settings");
        assert_eq!(conversation.meta(false).as_deref(), Some("Started 2:18 PM · 1 turn"));
        assert!(!conversation.is_live());
        assert!(transcript(ChatScenario::Streaming).is_live());
        assert_eq!(transcript(ChatScenario::Long).suggestions().len(), 1);
        let approval = transcript(ChatScenario::Approval);
        assert!(approval.live().and_then(|t| t.reply.as_ref()).and_then(Reply::waiting_command).is_some());
        assert_eq!(ChatScenario::parse("Streaming"), Some(ChatScenario::Streaming));
        assert_eq!(sessions().len(), 8);
    }

    #[test]
    fn the_sample_answers_the_actions() {
        let chat = DesignChat::new(ChatScenario::Approval);
        chat.decide(DARK_MODE, Decision::AllowOnce);
        assert!(chat.transcript().live().and_then(|t| t.reply.as_ref()).and_then(Reply::waiting_command).is_none());
        chat.stop(DARK_MODE);
        assert!(!chat.transcript().is_live());
        let draft = Draft { text: "Thanks".into(), mode: Mode::Edit, provider: None, orchestrate: false };
        // The fixture sends at once; its answer needs no waiting for.
        drop(chat.send(DARK_MODE, draft));
        assert_eq!(chat.transcript().turns().len(), 2);
        assert_eq!(chat.create(), NEW);
        assert!(chat.transcript().is_empty());
    }
}
