//! The transcript: messages and turns, streaming, queued messages and each turn's outcome.
//!
//! A session's transcript is the one canonical history: what you sent, and for each message
//! the reply that came back, step by step, as it streamed. Events from the feed change it
//! only through [`Transcript::apply`]; a message written while a turn is live waits in the
//! queue and becomes the next turn when that one ends. Every sentence the conversation shows
//! about a turn (a step's detail, its status, the closing line) is worded here.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Shared, immutable text: cloning it is a reference count, so view models can hold it
/// without copying.
pub type Text = Arc<str>;

/// A time of day on the user's clock, to the minute.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ClockTime {
    minutes: u16,
}

impl ClockTime {
    /// `hour`:`minute` (24-hour); `None` past 23:59.
    pub const fn new(hour: u8, minute: u8) -> Option<Self> {
        if hour < 24 && minute < 60 {
            Some(Self { minutes: hour as u16 * 60 + minute as u16 })
        } else {
            None
        }
    }

    /// The hour, 0–23.
    pub const fn hour(self) -> u8 {
        (self.minutes / 60) as u8
    }

    /// The minute, 0–59.
    pub const fn minute(self) -> u8 {
        (self.minutes % 60) as u8
    }

    /// "2:18 PM", or "14:18" on a 24-hour clock.
    pub fn label(self, h24: bool) -> String {
        let (hour, minute) = (self.hour(), self.minute());
        if h24 {
            return format!("{hour:02}:{minute:02}");
        }
        let half = if hour < 12 { "AM" } else { "PM" };
        let twelve = match hour % 12 {
            0 => 12,
            h => h,
        };
        format!("{twelve}:{minute:02} {half}")
    }
}

/// How long something took, as the conversation says it: "42s", "3m 04s", "1h 05m".
pub fn elapsed(took: Duration) -> String {
    let secs = took.as_secs();
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m {:02}s", secs / 60, secs % 60),
        _ => format!("{}h {:02}m", secs / 3600, secs / 60 % 60),
    }
}

/// How long a command took: tenths under ten seconds ("1.4s"), else as [`elapsed`].
pub fn command_time(took: Duration) -> String {
    if took < Duration::from_secs(10) {
        let tenths = (took.as_millis() + 50) / 100;
        format!("{}.{}s", tenths / 10, tenths % 10)
    } else {
        elapsed(took)
    }
}

/// `count` and the noun, singular for one: "1 file", "9 files".
pub(crate) fn counted(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

pub use super::sessions::SessionId;

/// A turn's identity within its session.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct TurnId(pub u64);

/// A message you sent (or wrote while a turn was live). Its text is Markdown-lite (inline
/// `` `code` ``, `_path_`), read by [`super::rich`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Message {
    /// What you wrote.
    pub text: Text,
    /// When you sent it.
    pub at: ClockTime,
}

/// Where the router sent a turn, and why.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Route {
    /// The provider ("Claude").
    pub provider: Text,
    /// The model ("Sonnet 5.5").
    pub model: Text,
    /// The router's reason ("feature change · 88% sure").
    pub why: Text,
}

/// What a step's status mark says about it, for its colour.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// Still going, or nothing to judge: muted.
    Neutral,
    /// Done and well: added.
    Ok,
    /// Failed: alert, semibold.
    Fail,
    /// Waiting for you: stale.
    Wait,
}

/// What a step waiting for your approval says.
pub const WAITING_FOR_YOU: &str = "Waiting for you";

/// A command the agent ran (a shell row).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Command {
    /// The command line, without the prompt.
    pub line: Text,
    /// Where it is.
    pub state: CommandState,
}

/// Where a command is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandState {
    /// Running now.
    Running,
    /// Waiting for your approval.
    WaitingForYou,
    /// Finished with an exit code.
    Exited {
        /// The exit code; 0 is success.
        code: i32,
        /// How long it ran.
        took: Duration,
    },
    /// Cut short: you stopped the turn before it reported.
    Stopped,
    /// Never reported: the turn failed before it did, so it is not known to have run.
    NotRun,
}

impl Command {
    /// The status at the row's end: "✓ exit 0 · 1.4s" (the time dropped when the column is
    /// narrow), "✗ exit 2 · 31s", "● running", "Waiting for you".
    pub fn status(&self, narrow: bool) -> String {
        match self.state {
            CommandState::Running => "● running".to_owned(),
            CommandState::WaitingForYou => WAITING_FOR_YOU.to_owned(),
            CommandState::Stopped => "■ stopped".to_owned(),
            CommandState::NotRun => "– not run".to_owned(),
            CommandState::Exited { code, took } => {
                let mark = if code == 0 { "✓" } else { "✗" };
                // A command whose time was not reported says no time.
                if narrow || took.is_zero() {
                    format!("{mark} exit {code}")
                } else {
                    format!("{mark} exit {code} · {}", command_time(took))
                }
            }
        }
    }

    /// What "Always allow" would remember: the program and its first word ("pnpm test" for
    /// "pnpm test --filter settings"); `None` for an empty line.
    pub fn always_rule(&self) -> Option<String> {
        let words: Vec<&str> = self.line.split_whitespace().take(2).filter(|w| !w.starts_with('-')).collect();
        (!words.is_empty()).then(|| words.join(" "))
    }

    /// The status's tone.
    pub fn tone(&self) -> Tone {
        match self.state {
            CommandState::Running | CommandState::Stopped | CommandState::NotRun => Tone::Neutral,
            CommandState::WaitingForYou => Tone::Wait,
            CommandState::Exited { code: 0, .. } => Tone::Ok,
            CommandState::Exited { .. } => Tone::Fail,
        }
    }
}

/// What the agent has read, searched and run so far in a turn (one "Read" row).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Reading {
    /// Files read.
    pub files: u32,
    /// Searches made.
    pub searches: u32,
    /// Commands run.
    pub commands: u32,
    /// Files being read now; 0 once reading is done.
    pub reading: u32,
    /// Commands run while reading that failed.
    pub failed: u32,
    /// What the "files" count counts: files, or turns of the shared history.
    pub noun: Noun,
}

/// What a Read row counts.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Noun {
    /// Files of the folder ("2 files").
    #[default]
    File,
    /// Turns of the shared history ("412 turns").
    Turn,
}

impl Noun {
    /// `count` of this noun: "1 file", "412 turns".
    fn counted(self, count: u32) -> String {
        match self {
            Self::File => counted(count, "file", "files"),
            Self::Turn => counted(count, "turn", "turns"),
        }
    }
}

/// A step of a reply, in the order it happened.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Step {
    /// The router's choice.
    Route(Route),
    /// Reading the code.
    Read(Reading),
    /// Editing a file.
    Edit {
        /// The file.
        path: Text,
        /// Lines added.
        added: u32,
        /// Lines removed.
        removed: u32,
    },
    /// An edit of a file waiting for your approval (its card is over the box).
    EditWaiting {
        /// The file.
        path: Text,
    },
    /// A tool call waiting for your answer ("linear · create_issue").
    ToolWaiting {
        /// The server and the tool.
        call: Text,
    },
    /// Running a command.
    Run(Command),
    /// A provider ran out of plan part-way through; another took over.
    Failover {
        /// The note row: "Claude hit its 5-hour limit mid-turn · back at 4:10 PM".
        note: Text,
        /// What the turn used of the provider that ran out (100% of its window).
        spent: PlanShare,
    },
    /// A model answered that its own environment stopped it; the turn went to the next one
    /// (or its answer stands). One quiet row, never a failure.
    Reroute(super::reroute::Reroute),
}

impl Step {
    /// The verb in the step's gutter ("Route", "Read", "Edit"); a command has none (it is a
    /// shell row).
    pub fn verb(&self) -> &'static str {
        match self {
            Self::Route(_) => "Route",
            Self::Read(_) => "Read",
            Self::Edit { .. } | Self::EditWaiting { .. } => "Edit",
            Self::ToolWaiting { .. } => "Tool",
            Self::Run(_) => "Run",
            Self::Failover { .. } => "Note",
            Self::Reroute(_) => "Reroute",
        }
    }
}

impl Reading {
    /// "9 files · searched 1 · ran 1 command"; "ran 1" when the column is narrow.
    pub fn detail(&self, narrow: bool) -> String {
        let mut parts = vec![self.noun.counted(self.files)];
        if self.searches > 0 {
            parts.push(format!("searched {}", self.searches));
        }
        if self.commands > 0 {
            parts.push(if narrow { format!("ran {}", self.commands) } else { format!("ran {}", counted(self.commands, "command", "commands")) });
        }
        parts.join(" · ")
    }

    /// The status: "● reading 1" while reading, then "✓", or "✓ all exit 0 ›" when commands
    /// ran and every one passed ("✓ ›" narrow), "✗ 1 failed ›" when one did not.
    pub fn status(&self, narrow: bool) -> (String, Tone) {
        if self.reading > 0 {
            return (format!("● reading {}", self.reading), Tone::Neutral);
        }
        match (self.commands, self.failed) {
            (0, _) => ("✓".to_owned(), Tone::Ok),
            (_, failed @ 1..) => (format!("✗ {failed} failed ›"), Tone::Fail),
            (_, _) if narrow => ("✓ ›".to_owned(), Tone::Ok),
            (_, _) => ("✓ all exit 0 ›".to_owned(), Tone::Ok),
        }
    }
}

/// A share of a provider's plan window a turn used ("2% of Claude 5-hour").
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlanShare {
    /// Whole percent of the window.
    pub percent: u8,
    /// The provider.
    pub provider: Text,
    /// The window ("5-hour", "daily").
    pub window: Text,
}

/// How a finished turn ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// The reply is complete.
    Answered {
        /// How long the turn took.
        worked: Duration,
        /// What it used of the plan, when known.
        plan: Option<PlanShare>,
        /// How many thoughts it recorded (the "n thoughts ›" link).
        thoughts: u32,
    },
    /// The provider failed partway ("Coverage · Failed turn").
    Failed {
        /// Why, in the provider's words cleaned up.
        reason: Text,
        /// How long it ran before failing.
        worked: Duration,
    },
    /// You stopped it.
    Stopped {
        /// How long it ran.
        worked: Duration,
    },
    /// The provider refused the request.
    Refused {
        /// Its reason.
        reason: Text,
    },
    /// No provider could take the turn; the card says why each one could not (see
    /// [`super::outcomes::no_route`]). The engine's own words are kept for when no card can
    /// be drawn.
    NoRoute {
        /// What the engine said, cleaned up.
        reason: Text,
    },
    /// Every provider that could take it is at its limit.
    LimitHit {
        /// When the first one has room again.
        until: ClockTime,
    },
}

impl Outcome {
    /// The closing line of an answered turn, without its thoughts link: "Worked for 42s ·
    /// used 2% of Claude 5-hour ·". `None` for the other outcomes, which the notices draw.
    pub fn closing(&self) -> Option<String> {
        self.closing_after(&[])
    }

    /// As [`Self::closing`] for a turn that began on other providers (`earlier`, in order, from
    /// its failover steps): "Worked for 1m 02s · used 100% of Claude 5-hour, 2% of Codex 5-hour ·".
    pub fn closing_after(&self, earlier: &[&PlanShare]) -> Option<String> {
        let share = |plan: &PlanShare| format!("{}% of {} {}", plan.percent, plan.provider, plan.window);
        let used = |plan: &Option<PlanShare>| {
            let parts: Vec<String> = earlier.iter().map(|p| share(p)).chain(plan.iter().map(share)).collect();
            (!parts.is_empty()).then(|| parts.join(", "))
        };
        match self {
            // A turn whose length was not reported (a session opened from history) says only
            // that it is done.
            Self::Answered { worked, plan, .. } if worked.is_zero() => Some(match used(plan) {
                Some(used) => format!("Used {used} ·"),
                None => "Done ·".to_owned(),
            }),
            Self::Answered { worked, plan, .. } => Some(match used(plan) {
                Some(used) => format!("Worked for {} · used {used} ·", elapsed(*worked)),
                None => format!("Worked for {} ·", elapsed(*worked)),
            }),
            _ => None,
        }
    }

    /// "3 thoughts ›" ("1 thought ›"), or "3 thoughts ▾" while they are `open`; `None` when
    /// none were recorded or the turn did not answer.
    pub fn thoughts_link(&self, open: bool) -> Option<String> {
        match self {
            Self::Answered { thoughts, .. } if *thoughts > 0 => {
                Some(format!("{} {}", counted(*thoughts, "thought", "thoughts"), if open { "▾" } else { "›" }))
            }
            _ => None,
        }
    }
}

/// Where a reply is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReplyState {
    /// Still streaming.
    Streaming {
        /// Its latest thought, shown after "Thinking".
        thought: Option<Text>,
        /// How long the turn has run.
        elapsed: Duration,
    },
    /// Finished.
    Done(Outcome),
}

/// The provider's reply to one message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reply {
    /// The provider answering.
    pub provider: Text,
    /// Its model.
    pub model: Text,
    /// When the reply started (streaming) or finished.
    pub at: ClockTime,
    /// Its steps so far.
    pub steps: Vec<Step>,
    /// Its text so far, Markdown-lite for [`super::rich`].
    pub body: String,
    /// Where it is.
    pub state: ReplyState,
    /// Replies the agent offers you ("Yes, post them"), shown over the composer once it ends.
    pub suggestions: Vec<Text>,
    /// What it thought before answering, one thought a paragraph (see [`super::thoughts`]):
    /// what the "n thoughts ›" link unfolds.
    pub thoughts: Vec<Text>,
}

impl Reply {
    /// A reply starting at `at` on `route`'s provider.
    pub fn routed(route: Route, at: ClockTime) -> Self {
        Self {
            provider: Arc::clone(&route.provider),
            model: Arc::clone(&route.model),
            at,
            steps: vec![Step::Route(route)],
            body: String::new(),
            state: ReplyState::Streaming { thought: None, elapsed: Duration::ZERO },
            suggestions: Vec::new(),
            thoughts: Vec::new(),
        }
    }

    /// Whether it is still streaming.
    pub fn is_live(&self) -> bool {
        matches!(self.state, ReplyState::Streaming { .. })
    }

    /// Whether any command of the reply failed.
    pub fn any_failed(&self) -> bool {
        self.steps.iter().any(|step| matches!(step, Step::Run(Command { state: CommandState::Exited { code, .. }, .. }) if *code != 0))
    }

    /// Whether a step waits for your approval (a command, or an edit).
    pub fn is_waiting(&self) -> bool {
        self.waiting_command().is_some() || self.steps.iter().any(|step| matches!(step, Step::EditWaiting { .. } | Step::ToolWaiting { .. }))
    }

    /// The command waiting for your approval, if any.
    pub fn waiting_command(&self) -> Option<&Command> {
        self.steps.iter().rev().find_map(|step| match step {
            Step::Run(command) if command.state == CommandState::WaitingForYou => Some(command),
            _ => None,
        })
    }
}

/// One message and the reply to it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Turn {
    /// Its identity.
    pub id: TurnId,
    /// What you sent.
    pub ask: Message,
    /// The reply; `None` until the router has picked a provider.
    pub reply: Option<Reply>,
}

impl Turn {
    /// Whether the turn is still going (not yet routed, or streaming).
    pub fn is_live(&self) -> bool {
        self.reply.as_ref().is_none_or(Reply::is_live)
    }
}

/// What a session is about and where it works.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionHead {
    /// The session.
    pub id: SessionId,
    /// Its title; `None` for a new session that has none yet.
    pub title: Option<Text>,
    /// When its first turn started.
    pub started: Option<ClockTime>,
    /// The folder it works in ("~/src/jev-switch").
    pub folder: Text,
}

/// The title a session without one shows.
pub const NEW_SESSION: &str = "New session";

/// What happened to a message you sent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sent {
    /// It started a turn.
    Started(TurnId),
    /// A turn is live: it waits in the queue at this position (1 is next).
    Queued(usize),
}

/// An event from the conversation feed, as a provider streams a turn.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    /// The router picked a provider for the live turn.
    Routed(Route),
    /// A new step.
    Step(Step),
    /// The latest step changed (a read count, a command finishing).
    StepChanged(Step),
    /// More reply text.
    Text(String),
    /// The agent's latest thought.
    Thought(Text),
    /// The turn has run this long.
    Tick(Duration),
    /// The turn ended.
    Finished(Outcome),
    /// Replies the agent offers once the turn ends.
    Suggest(Vec<Text>),
}

/// Why an event or action was refused; the transcript is left unchanged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refused {
    /// No turn is live to take the event.
    NoLiveTurn,
    /// The live turn has no reply yet (it is not routed).
    NotRouted,
    /// There is no step to change.
    NoStep,
    /// The queue has nothing at that position.
    NotQueued,
}

/// A session's transcript: its head, its turns in order, and messages queued behind a live
/// turn. The aggregate root: everything changes through its methods.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Transcript {
    head: SessionHead,
    turns: Vec<Turn>,
    queued: VecDeque<Message>,
    next_turn: u64,
    /// The files each message carried, by turn, in the order attached.
    files: HashMap<TurnId, Arc<[SentFile]>>,
    /// The files each queued message carries, by its place in the queue (none past the end).
    queued_files: VecDeque<Arc<[SentFile]>>,
}

/// A file a message carried, as the tray showed it: its name, and its size and lines when known
/// (a session reopened from disk knows only the path).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentFile {
    /// Where it is on disk.
    pub path: Arc<Path>,
    /// What it is called on the chip ("Pasted text", "theme-tokens.css").
    pub name: Arc<str>,
    /// Its size, when known.
    pub bytes: Option<u64>,
    /// Its lines, for a paste.
    pub lines: Option<u32>,
}

impl Transcript {
    /// An empty transcript for `head`.
    pub fn new(head: SessionHead) -> Self {
        Self { head, turns: Vec::new(), queued: VecDeque::new(), next_turn: 1, files: HashMap::new(), queued_files: VecDeque::new() }
    }

    /// A transcript with `turns` already in it (a session opened from history, the samples).
    pub fn with_turns(head: SessionHead, turns: Vec<Turn>) -> Self {
        let next_turn = turns.iter().map(|turn| turn.id.0).max().unwrap_or(0) + 1;
        Self { head, turns, queued: VecDeque::new(), next_turn, files: HashMap::new(), queued_files: VecDeque::new() }
    }

    /// This transcript with the files each message carried; a turn without any is left out.
    #[must_use]
    pub fn with_files(mut self, files: impl IntoIterator<Item = (TurnId, Vec<SentFile>)>) -> Self {
        self.files = files.into_iter().filter(|(_, paths)| !paths.is_empty()).map(|(turn, paths)| (turn, paths.into())).collect();
        self
    }

    /// The files `turn`'s message carried (none for most).
    pub fn files(&self, turn: TurnId) -> &[SentFile] {
        self.files.get(&turn).map_or(&[], |paths| paths)
    }

    /// This transcript with `queued` waiting behind its live turn, next first (a session
    /// whose queue the service keeps).
    #[must_use]
    pub fn with_queue(mut self, queued: impl IntoIterator<Item = Message>) -> Self {
        self.queued = queued.into_iter().collect();
        self
    }

    /// This transcript with the files each queued message carries, next first.
    #[must_use]
    pub fn with_queued_files(mut self, files: impl IntoIterator<Item = Vec<SentFile>>) -> Self {
        self.queued_files = files.into_iter().map(Into::into).collect();
        self
    }

    /// The files the queued message at `position` (1 is next) carries.
    pub fn queued_files(&self, position: usize) -> &[SentFile] {
        position.checked_sub(1).and_then(|index| self.queued_files.get(index)).map_or(&[], |files| files)
    }

    /// Whether `next` is this session after its first save gave it a lasting identity: another
    /// id, the same folder, and the same first message sent at the same time.
    pub fn saved_as(&self, next: &Transcript) -> bool {
        let first = |t: &Transcript| t.turns().first().map(|turn| (turn.ask.text.clone(), turn.ask.at));
        let (was, now) = (self.head(), next.head());
        was.id != now.id && was.folder == now.folder && was.started == now.started && first(self).is_some() && first(self) == first(next)
    }

    /// The session's head.
    pub fn head(&self) -> &SessionHead {
        &self.head
    }

    /// The turns, oldest first.
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    /// Messages waiting for the live turn to end, next first.
    pub fn queued(&self) -> impl ExactSizeIterator<Item = &Message> {
        self.queued.iter()
    }

    /// The message that goes back into the box: the last turn's, when the provider failed or
    /// refused it ("Your message is back in the box.").
    pub fn restored_draft(&self) -> Option<&str> {
        let turn = self.turns.last()?;
        match &turn.reply.as_ref()?.state {
            ReplyState::Done(Outcome::Failed { .. } | Outcome::Refused { .. }) => Some(&turn.ask.text),
            _ => None,
        }
    }

    /// Whether there is nothing in it yet (the welcome shows).
    pub fn is_empty(&self) -> bool {
        self.turns.is_empty()
    }

    /// The title to show: the session's, or "New session".
    pub fn title(&self) -> &str {
        self.head.title.as_deref().unwrap_or(NEW_SESSION)
    }

    /// "Started 2:18 PM · 1 turn"; `None` before the first turn.
    pub fn meta(&self, h24: bool) -> Option<String> {
        let started = self.head.started.or_else(|| self.turns.first().map(|turn| turn.ask.at))?;
        Some(format!("Started {} · {}", started.label(h24), counted(self.turns.len() as u32, "turn", "turns")))
    }

    /// The turn still going, if any.
    pub fn live(&self) -> Option<&Turn> {
        self.turns.last().filter(|turn| turn.is_live())
    }

    /// Whether a turn is live (the composer offers Stop and queues what you send).
    pub fn is_live(&self) -> bool {
        self.live().is_some()
    }

    /// The provider working on the live turn.
    pub fn busy_provider(&self) -> Option<&Text> {
        self.live().and_then(|turn| turn.reply.as_ref()).map(|reply| &reply.provider)
    }

    /// The suggestions of the last turn, once it has ended.
    pub fn suggestions(&self) -> &[Text] {
        match self.turns.last().and_then(|turn| turn.reply.as_ref()) {
            Some(reply) if !reply.is_live() => &reply.suggestions,
            _ => &[],
        }
    }

    /// Sends `message`: it starts a turn, or waits in the queue while one is live.
    pub fn send(&mut self, message: Message) -> Sent {
        if self.is_live() {
            self.queued.push_back(message);
            return Sent::Queued(self.queued.len());
        }
        Sent::Started(self.start(message))
    }

    fn start(&mut self, ask: Message) -> TurnId {
        let id = TurnId(self.next_turn);
        self.next_turn += 1;
        if self.head.started.is_none() {
            self.head.started = Some(ask.at);
        }
        self.turns.push(Turn { id, ask, reply: None });
        id
    }

    /// Takes back the queued message at `position` (1 is next), for editing or dropping.
    pub fn unqueue(&mut self, position: usize) -> Result<Message, Refused> {
        let index = position.checked_sub(1).ok_or(Refused::NotQueued)?;
        let message = self.queued.remove(index).ok_or(Refused::NotQueued)?;
        if index < self.queued_files.len() {
            self.queued_files.remove(index);
        }
        Ok(message)
    }

    /// Applies a feed event to the live turn, at `now` on the clock. When the turn ends and a
    /// message is queued, that message starts the next turn: its id is returned, so the
    /// caller sends it.
    pub fn apply(&mut self, event: Event, now: ClockTime) -> Result<Option<TurnId>, Refused> {
        let turn = self.turns.last_mut().filter(|turn| turn.is_live()).ok_or(Refused::NoLiveTurn)?;
        if let Event::Routed(route) = event {
            turn.reply = Some(Reply::routed(route, now));
            return Ok(None);
        }
        let reply = turn.reply.as_mut().ok_or(Refused::NotRouted)?;
        match event {
            Event::Routed(_) => {}
            Event::Step(step) => reply.steps.push(step),
            Event::StepChanged(step) => *reply.steps.last_mut().ok_or(Refused::NoStep)? = step,
            Event::Text(more) => reply.body.push_str(&more),
            Event::Thought(text) => {
                if let ReplyState::Streaming { thought, .. } = &mut reply.state {
                    *thought = Some(text);
                }
            }
            Event::Tick(took) => {
                if let ReplyState::Streaming { elapsed, .. } = &mut reply.state {
                    *elapsed = took;
                }
            }
            Event::Suggest(suggestions) => reply.suggestions = suggestions,
            Event::Finished(outcome) => {
                reply.state = ReplyState::Done(outcome);
                reply.at = now;
                self.queued_files.pop_front();
                return Ok(self.queued.pop_front().map(|next| self.start(next)));
            }
        }
        Ok(None)
    }

    /// Stops the live turn after `worked`; the queue is kept (it starts nothing until you
    /// send again).
    pub fn stop(&mut self, worked: Duration, now: ClockTime) -> Result<(), Refused> {
        let turn = self.turns.last_mut().filter(|turn| turn.is_live()).ok_or(Refused::NoLiveTurn)?;
        match turn.reply.as_mut() {
            Some(reply) => {
                reply.state = ReplyState::Done(Outcome::Stopped { worked });
                reply.at = now;
            }
            // Stopped before routing: the message comes back as unanswered.
            None => {
                let ask = self.turns.pop().map(|turn| turn.ask);
                if let Some(ask) = ask {
                    self.queued.push_front(ask);
                    if !self.queued_files.is_empty() {
                        self.queued_files.push_front(Arc::from([]));
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_reply_with_a_waiting_edit_or_tool_is_waiting() {
        let mut reply = crate::infrastructure::fixture::transcript(crate::infrastructure::fixture::ChatScenario::ApprovalEdit).turns()[0].reply.clone().unwrap_or_else(|| unreachable!("the sample has a reply"));
        assert!(reply.is_waiting() && reply.waiting_command().is_none());
        reply.steps.pop();
        assert!(!reply.is_waiting());
    }

    use super::*;

    fn at(hour: u8, minute: u8) -> ClockTime {
        ClockTime::new(hour, minute).unwrap_or_default()
    }

    fn head() -> SessionHead {
        SessionHead { id: SessionId(1), title: None, started: None, folder: "~/src/jev-switch".into() }
    }

    fn message(text: &str) -> Message {
        Message { text: text.into(), at: at(14, 18) }
    }

    fn route() -> Route {
        Route { provider: "Claude".into(), model: "Sonnet 5.5".into(), why: "feature change · 88% sure".into() }
    }

    #[test]
    fn clock_times_read_as_the_design_writes_them() {
        assert_eq!(at(14, 18).label(false), "2:18 PM");
        assert_eq!(at(11, 24).label(false), "11:24 AM");
        assert_eq!(at(0, 5).label(false), "12:05 AM");
        assert_eq!(at(12, 0).label(false), "12:00 PM");
        assert_eq!(at(14, 18).label(true), "14:18");
        assert_eq!(ClockTime::new(24, 0), None);
    }

    #[test]
    fn durations_read_as_the_design_writes_them() {
        assert_eq!(elapsed(Duration::from_secs(42)), "42s");
        assert_eq!(elapsed(Duration::from_secs(184)), "3m 04s");
        assert_eq!(elapsed(Duration::from_secs(152)), "2m 32s");
        assert_eq!(elapsed(Duration::from_secs(3900)), "1h 05m");
        assert_eq!(command_time(Duration::from_millis(1400)), "1.4s");
        assert_eq!(command_time(Duration::from_secs(31)), "31s");
        assert_eq!(command_time(Duration::from_millis(9960)), "10.0s");
    }

    #[test]
    fn a_reading_shortens_in_a_narrow_column() {
        let read = Reading { files: 9, searches: 1, commands: 1, reading: 0, failed: 0, noun: Noun::File };
        assert_eq!(read.detail(false), "9 files · searched 1 · ran 1 command");
        assert_eq!(read.detail(true), "9 files · searched 1 · ran 1");
        assert_eq!(read.status(false), ("✓ all exit 0 ›".to_owned(), Tone::Ok));
        assert_eq!(read.status(true), ("✓ ›".to_owned(), Tone::Ok));
        let quiet = Reading { files: 2, searches: 1, commands: 0, reading: 0, failed: 0, noun: Noun::File };
        assert_eq!(quiet.detail(false), "2 files · searched 1");
        assert_eq!(quiet.status(false).0, "✓");
        let busy = Reading { reading: 1, ..read };
        assert_eq!(busy.status(false), ("● reading 1".to_owned(), Tone::Neutral));
        assert_eq!(Reading { files: 1, ..quiet }.detail(false), "1 file · searched 1");
        assert_eq!(Reading { failed: 1, ..read }.status(false), ("✗ 1 failed ›".to_owned(), Tone::Fail));
    }

    #[test]
    fn commands_say_how_they_ended() {
        let ok = Command { line: "pnpm test".into(), state: CommandState::Exited { code: 0, took: Duration::from_millis(1400) } };
        assert_eq!(ok.status(false), "✓ exit 0 · 1.4s");
        assert_eq!(ok.status(true), "✓ exit 0");
        assert_eq!(ok.tone(), Tone::Ok);
        assert_eq!(ok.always_rule().as_deref(), Some("pnpm test"));
        let flagged = Command { line: "ls -la".into(), state: CommandState::Running };
        assert_eq!(flagged.always_rule().as_deref(), Some("ls"));
        let failed = Command { state: CommandState::Exited { code: 2, took: Duration::from_secs(31) }, ..ok.clone() };
        assert_eq!(failed.status(false), "✗ exit 2 · 31s");
        assert_eq!(failed.tone(), Tone::Fail);
        let waiting = Command { state: CommandState::WaitingForYou, ..ok.clone() };
        assert_eq!((waiting.status(false).as_str(), waiting.tone()), ("Waiting for you", Tone::Wait));
        // A command that never reported is not given an exit code it never had.
        let cut = Command { state: CommandState::Stopped, ..ok.clone() };
        assert_eq!((cut.status(false).as_str(), cut.tone()), ("■ stopped", Tone::Neutral));
        let unknown = Command { state: CommandState::NotRun, ..ok };
        assert_eq!((unknown.status(true).as_str(), unknown.tone()), ("– not run", Tone::Neutral));
    }

    #[test]
    fn an_answered_turn_closes_with_its_time_plan_and_thoughts() {
        let plan = PlanShare { percent: 2, provider: "Claude".into(), window: "5-hour".into() };
        let answered = Outcome::Answered { worked: Duration::from_secs(42), plan: Some(plan), thoughts: 3 };
        assert_eq!(answered.closing().as_deref(), Some("Worked for 42s · used 2% of Claude 5-hour ·"));
        assert_eq!(answered.thoughts_link(false).as_deref(), Some("3 thoughts ›"));
        assert_eq!(answered.thoughts_link(true).as_deref(), Some("3 thoughts ▾"));
        assert_eq!(Outcome::Stopped { worked: Duration::from_secs(4) }.closing(), None);
    }

    #[test]
    fn a_read_row_names_what_it_counted() {
        let files = Reading { files: 412, searches: 0, commands: 2, reading: 0, failed: 0, noun: Noun::File };
        let turns = Reading { noun: Noun::Turn, ..files };
        assert_eq!(files.detail(false), "412 files · ran 2 commands");
        assert_eq!(turns.detail(false), "412 turns · ran 2 commands");
        assert_eq!(turns.detail(true), "412 turns · ran 2");
        assert_eq!(Reading { files: 1, noun: Noun::Turn, ..Reading::default() }.detail(false), "1 turn");
    }

    #[test]
    fn a_turn_that_changed_providers_closes_with_each_ones_share() {
        let share = |percent, provider: &str| PlanShare { percent, provider: provider.into(), window: "5-hour".into() };
        let answered = Outcome::Answered { worked: Duration::from_secs(62), plan: Some(share(2, "Codex")), thoughts: 4 };
        assert_eq!(
            answered.closing_after(&[&share(100, "Claude")]).as_deref(),
            Some("Worked for 1m 02s · used 100% of Claude 5-hour, 2% of Codex 5-hour ·")
        );
        let unreported = Outcome::Answered { worked: Duration::from_secs(62), plan: None, thoughts: 0 };
        assert_eq!(unreported.closing_after(&[&share(100, "Claude")]).as_deref(), Some("Worked for 1m 02s · used 100% of Claude 5-hour ·"));
        assert_eq!(unreported.closing().as_deref(), Some("Worked for 1m 02s ·"));
    }

    #[test]
    fn a_turn_streams_then_finishes() {
        let mut transcript = Transcript::new(head());
        assert!(transcript.is_empty());
        assert_eq!(transcript.title(), NEW_SESSION);
        assert_eq!(transcript.meta(false), None);
        assert_eq!(transcript.send(message("Add a dark-mode toggle")), Sent::Started(TurnId(1)));
        assert!(transcript.is_live());
        assert_eq!(transcript.apply(Event::Text("early".into()), at(14, 18)), Err(Refused::NotRouted));
        assert_eq!(transcript.apply(Event::Routed(route()), at(14, 18)), Ok(None));
        assert_eq!(transcript.busy_provider().map(|p| &**p), Some("Claude"));
        let read = Reading { files: 1, searches: 0, commands: 0, reading: 1, failed: 0, noun: Noun::File };
        assert_eq!(transcript.apply(Event::Step(Step::Read(read)), at(14, 18)), Ok(None));
        let done = Reading { reading: 0, files: 2, ..read };
        assert_eq!(transcript.apply(Event::StepChanged(Step::Read(done)), at(14, 18)), Ok(None));
        assert_eq!(transcript.apply(Event::Text("Settings now ".into()), at(14, 18)), Ok(None));
        assert_eq!(transcript.apply(Event::Text("has a Theme control.".into()), at(14, 18)), Ok(None));
        assert_eq!(transcript.apply(Event::Thought("Checking the store".into()), at(14, 18)), Ok(None));
        assert_eq!(transcript.apply(Event::Tick(Duration::from_secs(12)), at(14, 18)), Ok(None));
        let reply = transcript.live().and_then(|turn| turn.reply.as_ref()).cloned();
        assert_eq!(reply.as_ref().map(|r| r.steps.len()), Some(2));
        assert_eq!(reply.as_ref().map(|r| r.body.as_str()), Some("Settings now has a Theme control."));
        assert_eq!(
            reply.map(|r| r.state),
            Some(ReplyState::Streaming { thought: Some("Checking the store".into()), elapsed: Duration::from_secs(12) })
        );
        let outcome = Outcome::Answered { worked: Duration::from_secs(42), plan: None, thoughts: 0 };
        assert_eq!(transcript.apply(Event::Finished(outcome), at(14, 19)), Ok(None));
        assert!(!transcript.is_live());
        assert_eq!(transcript.meta(false).as_deref(), Some("Started 2:18 PM · 1 turn"));
        assert_eq!(transcript.apply(Event::Tick(Duration::from_secs(1)), at(14, 19)), Err(Refused::NoLiveTurn));
    }

    #[test]
    fn a_message_sent_during_a_turn_waits_and_starts_the_next() {
        let mut transcript = Transcript::new(head());
        transcript.send(message("first"));
        assert_eq!(transcript.send(message("second")), Sent::Queued(1));
        assert_eq!(transcript.send(message("third")), Sent::Queued(2));
        assert_eq!(transcript.unqueue(2).map(|m| m.text), Ok("third".into()));
        assert_eq!(transcript.unqueue(5), Err(Refused::NotQueued));
        assert_eq!(transcript.unqueue(0), Err(Refused::NotQueued));
        transcript.apply(Event::Routed(route()), at(14, 18)).ok();
        transcript.apply(Event::Suggest(vec!["Yes, post them".into()]), at(14, 18)).ok();
        assert!(transcript.suggestions().is_empty(), "suggestions wait for the turn to end");
        let outcome = Outcome::Answered { worked: Duration::from_secs(5), plan: None, thoughts: 0 };
        assert_eq!(transcript.apply(Event::Finished(outcome), at(14, 19)), Ok(Some(TurnId(2))));
        assert_eq!(transcript.turns().len(), 2);
        assert_eq!(transcript.queued().len(), 0);
        assert!(transcript.is_live());
        assert!(transcript.suggestions().is_empty(), "the next turn is live");
    }

    #[test]
    fn queued_files_stay_with_their_message_when_one_is_taken_back() {
        let file = |name: &str| SentFile { path: Path::new(name).into(), name: name.into(), bytes: None, lines: None };
        let mut transcript = Transcript::new(head())
            .with_queue([message("a"), message("b"), message("c")])
            .with_queued_files([vec![file("a.png")], vec![], vec![file("c.css"), file("c.md")]]);
        assert!(transcript.unqueue(1).is_ok());
        assert!(transcript.queued_files(1).is_empty(), "b carries nothing");
        assert_eq!(transcript.queued_files(2).iter().map(|f| &*f.name).collect::<Vec<_>>(), ["c.css", "c.md"]);
        assert!(transcript.queued_files(3).is_empty() && transcript.queued_files(0).is_empty());
    }

    #[test]
    fn stopping_ends_the_reply_or_returns_an_unrouted_message() {
        let mut transcript = Transcript::new(head());
        transcript.send(message("first"));
        assert_eq!(transcript.stop(Duration::ZERO, at(14, 18)), Ok(()));
        assert!(transcript.is_empty());
        assert_eq!(transcript.queued().map(|m| m.text.clone()).collect::<Vec<_>>(), vec![Text::from("first")]);
        let queued = transcript.unqueue(1);
        assert!(queued.is_ok());
        transcript.send(message("again"));
        transcript.apply(Event::Routed(route()), at(14, 18)).ok();
        assert_eq!(transcript.stop(Duration::from_secs(9), at(14, 20)), Ok(()));
        let state = transcript.turns()[0].reply.as_ref().map(|r| r.state.clone());
        assert_eq!(state, Some(ReplyState::Done(Outcome::Stopped { worked: Duration::from_secs(9) })));
        assert_eq!(transcript.stop(Duration::ZERO, at(14, 20)), Err(Refused::NoLiveTurn));
    }

    #[test]
    fn a_reply_knows_its_failures_and_what_waits_for_you() {
        let mut reply = Reply::routed(route(), at(14, 18));
        assert!(!reply.any_failed());
        reply.steps.push(Step::Run(Command { line: "pnpm tsc".into(), state: CommandState::Exited { code: 2, took: Duration::from_secs(31) } }));
        reply.steps.push(Step::Run(Command { line: "pnpm test".into(), state: CommandState::WaitingForYou }));
        assert!(reply.any_failed());
        assert_eq!(reply.waiting_command().map(|c| &*c.line), Some("pnpm test"));
        assert_eq!(Step::Route(route()).verb(), "Route");
    }

    #[test]
    fn a_failed_turn_puts_its_message_back_and_an_answered_one_does_not() {
        let mut reply = Reply::routed(route(), at(14, 18));
        let turn = |reply: Reply| Turn { id: TurnId(1), ask: message("Add a toggle"), reply: Some(reply) };
        assert_eq!(Transcript::with_turns(head(), vec![turn(reply.clone())]).restored_draft(), None);
        reply.state = ReplyState::Done(Outcome::Failed { reason: "Claude quit before finishing.".into(), worked: Duration::from_secs(5) });
        assert_eq!(Transcript::with_turns(head(), vec![turn(reply.clone())]).restored_draft(), Some("Add a toggle"));
        reply.state = ReplyState::Done(Outcome::Stopped { worked: Duration::from_secs(5) });
        assert_eq!(Transcript::with_turns(head(), vec![turn(reply)]).restored_draft(), None);
    }

    #[test]
    fn a_first_save_is_the_same_session_and_another_new_one_is_not() {
        let at = ClockTime::new(9, 5);
        let ask = |text: &str| Turn { id: TurnId(1), ask: Message { text: text.into(), at: at.unwrap() }, reply: None };
        let new = Transcript::with_turns(SessionHead { started: at, ..head() }, vec![ask("Add a toggle")]);
        let saved = Transcript::with_turns(SessionHead { id: SessionId(2), started: at, ..head() }, vec![ask("Add a toggle")]);
        let other = Transcript::with_turns(SessionHead { id: SessionId(3), started: at, ..head() }, vec![ask("Fix the test")]);
        assert!(new.saved_as(&saved));
        assert!(!new.saved_as(&other), "another session started the same minute");
        assert!(!new.saved_as(&new), "the same identity is no save");
        assert!(!Transcript::with_turns(head(), Vec::new()).saved_as(&Transcript::with_turns(SessionHead { id: SessionId(2), ..head() }, Vec::new())));
    }
}
