//! The design's sample conversation, sessions and attachments: what the Chat frames draw
//! ("Conversation", "Long turn", "Empty", "Streaming", "Approval"), behind the same ports the
//! live gateway will implement. Sending, stopping and approving change the sample as the
//! real thing would, so the screen can be driven without an account.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use jev_usage_core::ipc::ProviderKey;

use crate::application::ports::{
    Approve, Ask, Changed, Choices, ConversationFeed, ChatPorts, Decision, Draft, Preview, Standing, QuestionAnswer, Room, WorkingFolder, SendAnswer, Sender, Sessions, Stop,
};
use crate::domain::pick::{Catalog, CatalogProvider, Pin};
use crate::domain::question::{Field, Form, Kind, Question, Reply as QuestionReply};
use crate::domain::constellation::{Family, Mark, Phase, TurnShape};
use crate::domain::outcomes::{self, Failure};
use crate::domain::room::{FileChange, Footprint, ProviderRoom};
use crate::domain::sessions::{Day, FolderError, FolderLister, Session};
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
    /// "Approval · edit": the same turn waiting to edit a file.
    ApprovalEdit,
    /// "Attach · Menu": the + menu open.
    AttachMenu,
    /// "Attach · Tray": four attachments and a draft in the composer.
    AttachTray,
    /// "Attachments · compact": the tray without the pasted text.
    AttachTrayFour,
    /// "Attach · Dropping": files hovering over the window.
    AttachDropping,
    /// "Attach · Sent": the message sent with its attachments.
    AttachSent,
    /// "Sessions drawer": the drawer open over the conversation.
    SessionsDrawer,
    /// "Session search": the drawer with a search typed.
    SessionSearch,
    /// "Folder picker": the working-folder picker open.
    FolderPicker,
    /// "Usage sheet": the usage sheet open.
    UsageSheet,
    /// "Coverage · Failed turn": Claude went quiet, and the message is back in the box.
    Failed,
    /// "O1": eight turns, scrolled to the sixth; the outline's rail at rest.
    Turns,
    /// "O4": the same with the outline's card open.
    TurnsOpen,
    /// "O3": the card open and the pointer on turn 3.
    TurnsHover,
    /// "O6": the title chip's list open as a sheet.
    TurnsSheet,
    /// "Team + MCP question": the linear server asks which team and priority.
    Question,
}

impl ChatScenario {
    /// Every scenario with its name on the command line.
    pub const ALL: [(Self, &'static str); 21] = [
        (Self::Conversation, "conversation"),
        (Self::Long, "long"),
        (Self::Empty, "empty"),
        (Self::Streaming, "streaming"),
        (Self::Approval, "approval"),
        (Self::ApprovalEdit, "approval-edit"),
        (Self::AttachMenu, "attach-menu"),
        (Self::AttachTray, "attach-tray"),
        (Self::AttachTrayFour, "attach-tray-four"),
        (Self::AttachDropping, "attach-dropping"),
        (Self::AttachSent, "attach-sent"),
        (Self::SessionsDrawer, "sessions"),
        (Self::SessionSearch, "session-search"),
        (Self::FolderPicker, "folder-picker"),
        (Self::UsageSheet, "usage-sheet"),
        (Self::Failed, "failed"),
        (Self::Turns, "turns"),
        (Self::TurnsOpen, "turns-open"),
        (Self::TurnsHover, "turns-hover"),
        (Self::TurnsSheet, "turns-sheet"),
        (Self::Question, "question"),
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

/// The dark-mode turn after Claude went quiet for a minute.
fn dark_mode_failed() -> Transcript {
    let transcript = dark_mode(false);
    let head = transcript.head().clone();
    let mut turn = transcript.turns()[0].clone();
    if let Some(reply) = turn.reply.as_mut() {
        reply.steps.truncate(2);
        reply.body.clear();
        reply.state = ReplyState::Done(Outcome::Failed {
            reason: outcomes::failure(Failure::Silent { seconds: 60 }, ProviderKey::Claude).into(),
            worked: Duration::from_secs(72),
        });
    }
    Transcript::with_turns(head, vec![turn])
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

/// The dark-mode turn while the linear server asks a question: the turn is live, reading done,
/// nothing else waiting.
fn dark_mode_asking() -> Transcript {
    let transcript = dark_mode(true);
    let head = transcript.head().clone();
    let mut turn = transcript.turns()[0].clone();
    if let Some(reply) = turn.reply.as_mut() {
        reply.steps.truncate(2);
    }
    Transcript::with_turns(head, vec![turn])
}

/// The question the sample's linear server asks: which team and priority.
fn linear_question() -> Question {
    let field = |name: &str, title: &str, required: bool, options: &[&str], default: &str| Field {
        name: name.into(),
        title: title.into(),
        description: "".into(),
        required,
        kind: Kind::Choice(options.iter().map(|o| (*o).into()).collect()),
        default: default.into(),
    };
    Question {
        request_id: "sample-question".into(),
        server: "linear".into(),
        message: "Which team and priority should the new issue get?".into(),
        form: Form::Fields(vec![
            field("team", "Team", true, &["Flashboard", "Gateway", "Docs"], "Flashboard"),
            field("priority", "Priority", false, &["Urgent", "High", "Medium", "Low"], "High"),
        ]),
    }
}

/// The turn outline's session: the dark-mode work in eight turns (the design's `TURNS`), the
/// third failed and the last waiting for you.
fn eight_turns() -> Transcript {
    let head = SessionHead { id: DARK_MODE, title: Some("Dark-mode toggle in Settings".into()), started: Some(at(14, 18)), folder: "~/src/jev-switch".into() };
    let answered = |seconds: u64, percent: u8| ReplyState::Done(Outcome::Answered {
        worked: Duration::from_secs(seconds),
        plan: Some(PlanShare { percent, provider: "Claude".into(), window: "5-hour".into() }),
        thoughts: 2,
    });
    let claude = |at: ClockTime, steps: Vec<Step>, body: &str, state: ReplyState| Reply {
        provider: "Claude".into(),
        model: "Sonnet 5.5".into(),
        at,
        steps,
        body: body.to_owned(),
        state,
        suggestions: Vec::new(),
    };
    let ask = |text: &str, at: ClockTime| Message { text: text.into(), at };
    let first = dark_mode(false).turns()[0].clone();
    let turns = vec![
        first,
        Turn {
            id: TurnId(2),
            ask: ask("Make System the default for new installs.", at(14, 24)),
            reply: Some(claude(at(14, 24), vec![route("Claude", "Sonnet 5.5", "small change · 93% sure")], "System is now the default. Existing installs keep their choice.", answered(21, 1))),
        },
        Turn {
            id: TurnId(3),
            ask: ask("Run the full test suite.", at(14, 31)),
            reply: Some(claude(at(14, 31), vec![route("Claude", "Sonnet 5.5", "run checks · 90% sure"), run("pnpm test", exited(1, 48_000))], "Two snapshot tests fail: the Theme control renders one pixel taller than the snapshot.", answered(64, 2))),
        },
        Turn {
            id: TurnId(4),
            ask: ask("The toggle flickers on launch before the theme loads. Can you fix it?", at(14, 38)),
            reply: Some(claude(at(14, 38), vec![route("Claude", "Sonnet 5.5", "bug fix · 89% sure")], "The theme was applied after the first paint. It is now read before the window opens.", answered(52, 2))),
        },
        Turn {
            id: TurnId(5),
            ask: ask("Fix the two failing snapshot tests.", at(14, 46)),
            reply: Some(claude(at(14, 46), vec![route("Claude", "Sonnet 5.5", "tests · 92% sure"), run("pnpm test --update", exited(0, 51_000))], "Both snapshots are updated and the suite passes.", answered(47, 1))),
        },
        Turn {
            id: TurnId(6),
            ask: ask("Make the Theme control match the Waffle segmented control, same height as the mode switch.", at(14, 58)),
            reply: Some(claude(
                at(14, 59),
                vec![
                    route("Claude", "Sonnet 5.5", "UI change · 91% sure"),
                    Step::Edit { path: "src/screens/Settings.svelte".into(), added: 9, removed: 14 },
                    run("pnpm test --filter settings", exited(0, 1600)),
                ],
                "The Theme control now uses the composer's segmented control, 32 px high, with System, Light and Dark as segments. I removed the old radio styles.",
                answered(38, 1),
            )),
        },
        Turn {
            id: TurnId(7),
            ask: ask("Write the changelog line for this.", at(15, 5)),
            reply: Some(Reply {
                provider: "Antigravity".into(),
                model: "Gemini 3 Flash".into(),
                at: at(15, 5),
                steps: Vec::new(),
                body: "Added under Unreleased: “Settings has a Theme control: System, Light or Dark.”".to_owned(),
                state: ReplyState::Done(Outcome::Answered { worked: Duration::ZERO, plan: None, thoughts: 0 }),
                suggestions: Vec::new(),
            }),
        },
        // Its command waits for you; the sample leaves the turn closed so the composer stays
        // in the frame.
        Turn {
            id: TurnId(8),
            ask: ask("Commit and push to the branch.", at(15, 7)),
            reply: Some(claude(at(15, 7), vec![route("Claude", "Sonnet 5.5", "git · 94% sure"), run("git push origin claude/dark-mode-toggle", CommandState::WaitingForYou)], "", answered(0, 0))),
        },
    ];
    Transcript::with_turns(head, turns)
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

/// The design's turn constellation: seven phases, 81 steps (the last phase's final mark is
/// the step running now, or an ordinary look once the turn is done).
pub fn design_turn(live: bool) -> TurnShape {
    use Family::{Act, Failed, Look, Running, Write};
    let phase = |name: &str, marks: &[(Family, u32)]| Phase {
        name: name.into(),
        marks: marks.iter().map(|&(family, steps)| Mark { family, steps }).collect(),
    };
    let last = if live { Running } else { Look };
    TurnShape {
        phases: vec![
            phase("Reading store.ts", &[(Look, 13), (Act, 1)]),
            phase("Reading settings.ts", &[(Look, 4), (Act, 2)]),
            phase("Reading +page.svelte", &[(Look, 11), (Act, 1)]),
            phase("Editing index.ts", &[(Write, 5), (Act, 2), (Look, 3), (Act, 2)]),
            phase("Reading settings.store.test.ts", &[(Look, 3), (Write, 1), (Look, 3), (Write, 1), (Look, 3), (Act, 1)]),
            phase("Running pnpm test", &[(Act, 1), (Failed, 1), (Look, 3), (Write, 1), (Act, 1), (Look, 2), (Act, 1)]),
            phase(
                if live { "Reading providers.ts" } else { "Answering" },
                &[(Look, 4), (Write, 1), (Look, 1), (Write, 1), (Look, 3), (Act, 1), (Look, 1), (last, 1)],
            ),
        ],
        live,
        time: if live { "2m 32s" } else { "3m 04s" }.into(),
        steps: if live { "read 6 · ran 1 · search 1" } else { "read 9 · ran 3 · search 1" }.into(),
        plan: if live { "+1% of Codex 5-hour" } else { "+2% of Codex 5-hour" }.into(),
    }
}

/// The scenario's transcript.
pub fn transcript(scenario: ChatScenario) -> Transcript {
    match scenario {
        ChatScenario::Conversation => dark_mode(false),
        ChatScenario::Failed => dark_mode_failed(),
        ChatScenario::Approval | ChatScenario::ApprovalEdit => dark_mode(true),
        ChatScenario::Question => dark_mode_asking(),
        ChatScenario::AttachMenu
        | ChatScenario::AttachTray
        | ChatScenario::AttachTrayFour
        | ChatScenario::AttachDropping
        | ChatScenario::AttachSent
        | ChatScenario::SessionsDrawer
        | ChatScenario::SessionSearch
        | ChatScenario::FolderPicker
        | ChatScenario::UsageSheet => dark_mode(false),
        ChatScenario::Turns | ChatScenario::TurnsOpen | ChatScenario::TurnsHover | ChatScenario::TurnsSheet => eight_turns(),
        ChatScenario::Long => pr_review(false),
        ChatScenario::Streaming => pr_review(true),
        ChatScenario::Empty => Transcript::new(SessionHead { id: NEW, title: None, started: None, folder: "~/src/jev-switch".into() }),
    }
}

/// The folder the samples work in: the design's "Working in" path, under the sample home.
const SAMPLE_FOLDER: &str = "/home/r/src/jev-switch/dashboard";

/// The sample disk: a few folders under the sample home, as the design's picker frames list them.
struct SampleFolders(HashMap<&'static str, Vec<&'static str>>);

impl FolderLister for SampleFolders {
    fn list(&self, path: &Path) -> Result<Vec<String>, FolderError> {
        let key = path.to_str().ok_or(FolderError::Unreadable)?;
        self.0.get(key).map(|names| names.iter().map(|n| (*n).to_owned()).collect()).ok_or(FolderError::NotFound)
    }
}

impl WorkingFolder for DesignChat {
    fn path(&self) -> PathBuf {
        self.folder.borrow().clone()
    }

    fn home(&self) -> Option<PathBuf> {
        Some(PathBuf::from("/home/r"))
    }

    fn lister(&self) -> Arc<dyn FolderLister> {
        let dirs = vec!["e2e", "scripts", "src", "src-tauri", "static"];
        Arc::new(SampleFolders(HashMap::from([
            ("/home/r/src/jev-switch/dashboard", dirs),
            ("/home/r/src/jev-switch", vec!["crates", "dashboard", "docs", "scripts"]),
            ("/home/r/src", vec!["jev-switch", "usage-io"]),
            ("/home/r", vec!["src", "Playground"]),
        ])))
    }

    fn change(&self, path: PathBuf) {
        *self.folder.borrow_mut() = path;
    }
}

/// The state the scenario's frame opens in.
pub fn preview(scenario: ChatScenario) -> Preview {
    match scenario {
        ChatScenario::ApprovalEdit => Preview::ApprovalEdit,
        ChatScenario::AttachMenu => Preview::AttachMenu,
        ChatScenario::AttachTray => Preview::AttachTray,
        ChatScenario::AttachTrayFour => Preview::AttachTrayFour,
        ChatScenario::Approval => Preview::Approval,
        ChatScenario::AttachDropping => Preview::AttachDropping,
        ChatScenario::AttachSent => Preview::AttachSent,
        ChatScenario::SessionsDrawer => Preview::SessionsDrawer,
        ChatScenario::SessionSearch => Preview::SessionSearch,
        ChatScenario::FolderPicker => Preview::FolderPicker,
        ChatScenario::UsageSheet => Preview::UsageSheet,
        ChatScenario::Turns => Preview::Turns,
        ChatScenario::TurnsOpen => Preview::TurnsOpen,
        ChatScenario::TurnsHover => Preview::TurnsHover,
        ChatScenario::TurnsSheet => Preview::TurnsSheet,
        ChatScenario::Question => Preview::Question,
        _ => Preview::Live,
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
        tags: Vec::new(),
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
    preview: Preview,
    folder: Rc<RefCell<PathBuf>>,
    /// The sessions the person archived, kept apart from the sample list.
    archived: Rc<RefCell<Vec<SessionId>>>,
    /// The model pin the person chose.
    pin: Rc<RefCell<Pin>>,
    /// The question a server asks, until it is answered.
    asked: Rc<RefCell<Option<Question>>>,
}

impl DesignChat {
    /// The samples, drawing `scenario`.
    pub fn new(scenario: ChatScenario) -> Self {
        Self { transcript: Rc::new(RefCell::new(Arc::new(transcript(scenario)))), preview: preview(scenario), folder: Rc::new(RefCell::new(PathBuf::from(SAMPLE_FOLDER))), archived: Rc::default(), pin: Rc::default(), asked: Rc::new(RefCell::new((scenario == ChatScenario::Question).then(linear_question))) }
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
            preview: self.preview,
            folder: Rc::new(self.clone()),
            feed: Box::new(self.clone()),
            send: Rc::new(self.clone()),
            stop: Rc::new(self.clone()),
            approve: Rc::new(self.clone()),
            ask: Rc::new(self.clone()),
            sessions: Rc::new(self.clone()),
            room: Box::new(self.clone()),
            choices: Rc::new(self.clone()),
        }
    }
}

impl Choices for DesignChat {
    fn standing(&self) -> Standing {
        Standing { pin: self.pin.borrow().clone(), ..Standing::default() }
    }

    /// The design's pickers frame: three providers with room, two that are not ready.
    fn catalog(&self) -> Catalog {
        let provider = |name: &str, ready: bool, detail: &str, models: &[&str]| CatalogProvider {
            name: name.into(),
            ready,
            detail: detail.into(),
            plan: None,
            models: models.iter().map(|m| (*m).into()).collect(),
        };
        Catalog {
            pin: self.pin.borrow().clone(),
            providers: vec![
                provider("Claude", true, "ready", &["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"]),
                provider("Codex", true, "ready", &["gpt-6.1-sol", "gpt-6.1-terra"]),
                provider("Antigravity", true, "ready", &["gemini-4-hydrogen"]),
                provider("DeepSeek", false, "no API key", &["deepseek-chat"]),
                provider("Grok", false, "not installed", &["grok-5"]),
            ],
        }
    }

    fn pick(&self, pin: Pin) {
        *self.pin.borrow_mut() = pin;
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

    /// The design's twelve: Claude 8, Codex 3, Antigravity 1.
    fn recent_turns(&self) -> Vec<Arc<str>> {
        ["Codex", "Claude", "Claude", "Antigravity", "Claude", "Codex", "Claude", "Claude", "Codex", "Claude", "Claude", "Claude"]
            .into_iter()
            .map(Into::into)
            .collect()
    }

    /// The design's 81-step turn in seven phases, for the PR review (finished, or running
    /// its last step while the reply streams); the other sessions have no turn to draw.
    fn turn_shape(&self) -> Option<TurnShape> {
        let transcript = self.transcript.borrow();
        if transcript.head().id != PR_REVIEW {
            return None;
        }
        let live = transcript.live().is_some();
        Some(design_turn(live))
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

impl Ask for DesignChat {
    /// The question the scenario asks, until it is answered.
    fn question(&self) -> Option<Question> {
        self.asked.borrow().clone()
    }

    /// Any answer settles the sample's question, as the real service would.
    fn answer(&self, _: &Question, _: QuestionReply) -> QuestionAnswer {
        self.asked.borrow_mut().take();
        Box::pin(std::future::ready(Ok(())))
    }
}

impl Sessions for DesignChat {
    fn list(&self) -> Vec<Session> {
        let archived = self.archived.borrow();
        sessions().into_iter().map(|session| Session { archived: session.archived || archived.contains(&session.id), ..session }).collect()
    }

    fn today(&self) -> Day {
        TODAY
    }

    fn archive(&self, session: SessionId, archived: bool) -> bool {
        if !sessions().iter().any(|s| s.id == session) {
            return false;
        }
        let mut kept = self.archived.borrow_mut();
        kept.retain(|&id| id != session);
        if archived {
            kept.push(session);
        }
        true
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
        let draft = Draft { text: "Thanks".into(), mode: Mode::Edit, pin: Pin::Auto, orchestrate: false, attachments: Vec::new() };
        // The fixture sends at once; its answer needs no waiting for.
        drop(chat.send(DARK_MODE, draft));
        assert_eq!(chat.transcript().turns().len(), 2);
        assert_eq!(chat.create(), NEW);
        assert!(chat.transcript().is_empty());
    }

    #[test]
    fn the_question_scenario_asks_until_it_is_answered() {
        let chat = DesignChat::new(ChatScenario::Question);
        let asked = chat.question().expect("a question");
        assert_eq!(&*asked.server, "linear");
        assert!(chat.transcript().is_live());
        drop(chat.answer(&asked, QuestionReply::Decline));
        assert!(chat.question().is_none());
        assert!(DesignChat::new(ChatScenario::Conversation).question().is_none());
        assert_eq!(ChatScenario::parse("question"), Some(ChatScenario::Question));
    }

    #[test]
    fn the_pin_the_person_picks_is_kept() {
        let chat = DesignChat::new(ChatScenario::Conversation);
        assert_eq!(chat.catalog().pin, Pin::Auto);
        chat.pick(Pin::Provider("Codex".into()));
        assert_eq!(chat.standing().pin, Pin::Provider("Codex".into()));
        assert!(chat.catalog().rows(&[]).iter().any(|row| row.selected && &*row.title == "Codex"));
    }

    #[test]
    fn archived_sessions_stay_apart_until_they_come_back() {
        let chat = DesignChat::new(ChatScenario::Conversation);
        assert!(chat.archive(SessionId(4), true));
        assert!(chat.list().iter().find(|s| s.id == SessionId(4)).is_some_and(|s| s.archived));
        assert!(chat.archive(SessionId(4), false));
        assert!(chat.list().iter().all(|s| !s.archived));
        assert!(!chat.archive(SessionId(99), true));
    }
}
