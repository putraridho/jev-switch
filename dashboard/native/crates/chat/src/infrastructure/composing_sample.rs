//! The design's commands, files, sessions and context numbers ("Composer, PR and terminal" ·
//! K and X) behind the composer's ports, so each frame can be drawn and driven without an
//! account. Compacting changes the sample as the real thing would: the size drops, the divider
//! appears, Undo puts it back; and it can be made to fail, as the design's "Compact failed".

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::application::composing::{CompactAnswer, Commands, Composing, ContextUse, Compaction, Files, Opening, References};
use crate::domain::context::{Card, CompactError, Compacted, Fit, Reading, WarmCache};
use crate::domain::mentions::{Item, Reference, Source};
use crate::domain::transcript::{ClockTime, Message, Noun, Outcome, Reading as Looked, Reply, ReplyState, SessionHead, SessionId, Step, Transcript, Turn, TurnId};

/// Which of the design's context frames the sample draws.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Context {
    /// No meter (the frames that came before it).
    #[default]
    Off,
    /// 296k of 1M: 30%, muted.
    Calm,
    /// 78%: ink, with Compact.
    Soon,
    /// 92%: alert, with Compact.
    Full,
    /// The provider reported nothing.
    Unknown,
    /// Pinned to a 272k window, 92% full.
    Near,
    /// 2% after compacting: the divider shows.
    Compacted,
}

/// What the sample holds, as compacting and Undo change it.
#[derive(Clone, Debug)]
struct State {
    reading: Option<Reading>,
    window_name: &'static str,
    auto: bool,
    done: Option<Compacted>,
    before: Option<Reading>,
    fails: bool,
}

/// The samples.
#[derive(Clone)]
pub struct SampleComposing {
    state: Rc<RefCell<State>>,
}

/// The conversation's turns the design says were folded.
const TURNS: u32 = 18;

impl SampleComposing {
    /// The samples for `context`; `fails` makes compacting fail.
    pub fn new(context: Context, fails: bool) -> Self {
        let window = |used: u64, window: u64| Some(Reading { used: Some(used), window: Some(window) });
        let (reading, name) = match context {
            Context::Off => (None, "Sonnet 5.5"),
            Context::Calm => (window(296_000, 1_000_000), "Sonnet 5.5"),
            Context::Soon => (window(780_000, 1_000_000), "Sonnet 5.5"),
            Context::Full => (window(920_000, 1_000_000), "Sonnet 5.5"),
            Context::Unknown => (Some(Reading::default()), "Sonnet 5.5"),
            Context::Near => (window(251_000, 272_000), "gpt-6.2-astra"),
            Context::Compacted => (window(22_000, 1_000_000), "Sonnet 5.5"),
        };
        let done = (context == Context::Compacted).then(compacted);
        let before = done.as_ref().and_then(|_| window(296_000, 1_000_000));
        Self { state: Rc::new(RefCell::new(State { reading, window_name: name, auto: true, done, before, fails })) }
    }

    /// Every port, over these samples.
    pub fn ports(&self) -> Composing {
        Composing {
            opening: Opening::Nothing,
            commands: Rc::new(self.clone()),
            files: Arc::new(SampleFiles),
            references: Rc::new(self.clone()),
            context: Rc::new(self.clone()),
            compaction: Rc::new(self.clone()),
            speech: Rc::new(super::speech::ScriptedSpeech::new(crate::domain::dictation::Availability::Ready)),
        }
    }
}

fn compacted() -> Compacted {
    Compacted { turns: TURNS, before: 296_000, after: 22_000, at: "3:11 PM".into() }
}

/// The names of the commands the sample registry holds besides the design's, so the registry
/// is the 58 the footer counts.
const OTHER_COMMANDS: [&str; 46] = [
    "/help", "/plan", "/ask", "/edit", "/auto", "/diff", "/commit", "/push", "/pull", "/pr", "/cost", "/usage", "/doctor", "/login", "/logout", "/init", "/memory", "/mcp", "/skills",
    "/theme", "/vim", "/exit", "/quit", "/status", "/tasks", "/todos", "/undo", "/clear", "/copy", "/export", "/import", "/fork", "/branch", "/merge", "/stash", "/log", "/tag", "/open",
    "/run", "/test", "/lint", "/build", "/deploy", "/bug", "/feedback", "/agents",
];

impl Commands for SampleComposing {
    fn items(&self) -> Arc<[Item]> {
        let mut items = vec![
            Item::command("/review", "Review uncommitted changes for bugs", "runs in Plan").with_hint("path or what to focus on"),
            Item::command("/rewind", "Go back to an earlier turn and put its edits back", ""),
            Item::command("/resume", "Open a past session", ""),
            Item::command("/rename", "Rename this session", ""),
            Item::command("/recipe", "Run a saved recipe", ""),
        ];
        items.extend(crate::domain::mentions::app_commands());
        items.extend(OTHER_COMMANDS.iter().map(|name| Item::command(name, "", "")));
        items.extend([
            Item::skill("/release-checklist", "Walk through docs/release-checklist.md", Source::Project, 1_800),
            Item::skill("/rust-refactor", "Split a module along the DDD layers", Source::Personal, 2_400),
            Item::skill("/figma-handoff", "Hand a frame to the build", Source::Project, 900).unavailable("Needs the Figma MCP server (off)", "Settings"),
        ]);
        items.into()
    }
}

impl References for SampleComposing {
    fn references(&self) -> Vec<Reference> {
        vec![
            Reference::session("Settings v3 layout", "Codex", "2 days ago", Some(2_100)),
            Reference::agent("Port settings store to runes", "DeepSeek", true, Some(1_200)),
        ]
    }
}

/// The design's files: the settings screens, and a few others an @ should not offer for "set".
pub struct SampleFiles;

impl Files for SampleFiles {
    fn walk(&self, _: PathBuf) -> Vec<Reference> {
        vec![
            Reference::file("screens/Settings.svelte", Some(1_600), true),
            Reference::file("stores/settings.svelte.ts", Some(400), true),
            Reference::file("components/SettingsRow.svelte", Some(900), false),
            Reference::folder("screens/settings/", 12, Some(14_000)),
            Reference::folder("crates/backend/", 214, Some(412_000)),
            Reference::file("CHANGELOG.md", Some(3_200), false),
            Reference::file("README.md", Some(1_100), false),
            Reference::file("Cargo.toml", Some(700), false),
        ]
    }
}

/// What the models in the card's list can hold, and what a request adds besides the session.
const FITS: [(&str, &str, &str, u64); 4] =
    [("Claude", "Sonnet 5.5", "1M", 1_000_000), ("Codex", "gpt-6.1-sol", "500k", 500_000), ("Grok", "4.7", "500k", 500_000), ("Codex", "gpt-6.2-astra", "272k", 272_000)];
/// The room a request keeps for the answer and what it adds.
const RESERVE: u64 = 24_000;

impl ContextUse for SampleComposing {
    fn reading(&self) -> Option<Reading> {
        self.state.borrow().reading
    }

    fn card(&self) -> Option<Card> {
        let state = self.state.borrow();
        let reading = state.reading?;
        let used = reading.used.unwrap_or(0);
        let pinned = state.window_name != "Sonnet 5.5";
        let fits = FITS
            .iter()
            .enumerate()
            .map(|(i, (provider, model, window_name, window))| {
                let fits = used + RESERVE <= *window;
                Fit {
                    provider: (*provider).into(),
                    model: format!("{model} · {window_name}").into(),
                    percent: fits.then(|| ((used as f64 * 100.0 / *window as f64).round()) as u8),
                    note: if i == 0 && fits { "last turn".into() } else { "".into() },
                    needs: (!fits).then_some(used + RESERVE),
                }
            })
            .collect();
        let files = if used > 100_000 { 49_000 } else { 0 };
        let tools = 16_000.min(used);
        let conversation = used.saturating_sub(files + tools);
        let turns = if state.done.is_some() { "Summary and 1 turn".to_owned() } else { format!("Conversation, {TURNS} turns") };
        let mut parts: Vec<(Arc<str>, u64)> = vec![(turns.into(), conversation)];
        if files > 0 {
            parts.push(("Files and command output".into(), files));
        }
        parts.push(("Tools and instructions".into(), tools));
        Some(Card {
            model: if pinned { "Codex gpt-6.2-astra".into() } else { "Claude Sonnet 5.5".into() },
            provider: if pinned { "Codex".into() } else { "Claude".into() },
            reading,
            parts,
            fits,
            cache: (used > 0).then_some(WarmCache { minutes: 3, counts_as: used * 34 / 296 }),
            after: (used > 22_000).then_some(22_000),
            cost: Some("about +1% of 5-hour".into()),
            auto: Some(state.auto),
        })
    }
}

impl Compaction for SampleComposing {
    fn compact(&self, _focus: &str) -> CompactAnswer {
        let result = {
            let mut state = self.state.borrow_mut();
            match (state.fails, state.reading) {
                (true, _) => Err(CompactError::NoSummary("Claude".into())),
                (false, Some(before @ Reading { used: Some(held), .. })) => {
                    let done = Compacted { after: 22_000, before: held, ..compacted() };
                    state.before = Some(before);
                    state.reading = Some(Reading { used: Some(done.after), ..before });
                    state.done = Some(done.clone());
                    Ok(done)
                }
                (false, _) => Err(CompactError::Unavailable),
            }
        };
        Box::pin(async move { result })
    }

    fn undo(&self) -> bool {
        let mut state = self.state.borrow_mut();
        match state.before.take() {
            Some(before) if state.done.is_some() => {
                state.reading = Some(before);
                state.done = None;
                true
            }
            _ => false,
        }
    }

    fn set_auto(&self, on: bool) {
        self.state.borrow_mut().auto = on;
    }

    fn done(&self) -> Option<Compacted> {
        self.state.borrow().done.clone()
    }

    fn undoable(&self) -> bool {
        self.state.borrow().before.is_some()
    }

    fn sent(&self) {
        self.state.borrow_mut().before = None;
    }
}

/// Which of the design's composer and context frames the sample draws (`--composer <name>`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frame {
    /// K1 and K2: "/re" typed, the commands and skills listed.
    Slash,
    /// K5 · "Tab completes, then the argument hint shows".
    SlashHint,
    /// K5 · "No match".
    SlashNoMatch,
    /// K5 · "While a turn runs".
    SlashRunning,
    /// K3 and K4: a mention inserted and "@set" being typed.
    Mention,
    /// K5 · "Mention bigger than the room left".
    MentionTooBig,
    /// X1 and X2: the context card open over the meter.
    Card,
    /// X5 · 78%: ink, with Compact.
    Soon,
    /// X5 · 92%: alert, with Compact.
    Full,
    /// X5 · the provider reported nothing.
    Unknown,
    /// X5 · compacting.
    Compacting,
    /// X5 · pinned to a 272k window.
    Near,
    /// X3 and X4: after compacting, the divider in the transcript.
    Compacted,
    /// X5 · compact failed.
    CompactFailed,
    /// S1 and S2: the side chat answered beside the working turn.
    Side,
    /// V1 and V2: dictation listening.
    Dictate,
    /// V3 · the speech model is not here yet: the offer.
    DictateOffer,
}

impl Frame {
    /// Every frame with its name on the command line.
    pub const ALL: [(Self, &'static str); 17] = [
        (Self::Slash, "slash"),
        (Self::SlashHint, "slash-hint"),
        (Self::SlashNoMatch, "slash-nomatch"),
        (Self::SlashRunning, "slash-running"),
        (Self::Mention, "mention"),
        (Self::MentionTooBig, "mention-toobig"),
        (Self::Card, "context"),
        (Self::Soon, "context-soon"),
        (Self::Full, "context-full"),
        (Self::Unknown, "context-unknown"),
        (Self::Compacting, "context-compacting"),
        (Self::Near, "context-near"),
        (Self::Compacted, "compacted"),
        (Self::CompactFailed, "compact-failed"),
        (Self::Side, "side"),
        (Self::Dictate, "dictate"),
        (Self::DictateOffer, "dictate-offer"),
    ];

    /// Reads a name from [`Self::ALL`].
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(frame, _)| *frame)
    }

    fn context(self) -> Context {
        match self {
            Self::Soon => Context::Soon,
            Self::Full => Context::Full,
            Self::Unknown => Context::Unknown,
            Self::Near => Context::Near,
            Self::Compacted => Context::Compacted,
            _ => Context::Calm,
        }
    }

    fn opening(self) -> Opening {
        match self {
            Self::Slash => Opening::Slash,
            Self::SlashHint => Opening::SlashHint,
            Self::SlashNoMatch => Opening::SlashNoMatch,
            Self::SlashRunning => Opening::SlashRunning,
            Self::Mention => Opening::Mention,
            Self::MentionTooBig => Opening::MentionTooBig,
            Self::Card => Opening::Card,
            Self::Compacting => Opening::Compacting,
            Self::CompactFailed => Opening::CompactFailed,
            Self::Side => Opening::SideChat,
            Self::Dictate => Opening::Dictating,
            Self::DictateOffer => Opening::DictationOffer,
            Self::Soon | Self::Full | Self::Unknown | Self::Near | Self::Compacted => Opening::Nothing,
        }
    }

    /// The ports for this frame.
    pub fn composing(self) -> Composing {
        let ports = Composing { opening: self.opening(), ..SampleComposing::new(self.context(), self == Self::CompactFailed).ports() };
        match self {
            Self::DictateOffer => Composing { speech: Rc::new(super::speech::ScriptedSpeech::new(crate::domain::dictation::Availability::NeedsModel(OFFER_MEGABYTES))), ..ports },
            _ => ports,
        }
    }

    /// Whether the frame shows a turn still working (the side chat answers beside one).
    pub fn working(self) -> bool {
        matches!(self, Self::SlashRunning | Self::Side)
    }

    /// The conversation the frame draws, when it is not the dark-mode session.
    pub fn transcript(self) -> Option<Transcript> {
        (self == Self::Compacted).then(after_compacting)
    }
}

/// The speech model's size in the design's offer.
const OFFER_MEGABYTES: u32 = 142;

/// The session after compacting: the eighteen turns are one summary, and the next message and
/// its answer follow.
fn after_compacting() -> Transcript {
    let head = SessionHead { id: SessionId(2), title: Some("Dark-mode toggle in Settings".into()), started: Some(time(14, 18)), folder: "~/src/jev-switch".into() };
    let steps = vec![
        Step::Read(Looked { files: 1, searches: 0, commands: 0, reading: 0, failed: 0, noun: Noun::File }),
        Step::Edit { path: "CHANGELOG.md".into(), added: 1, removed: 0 },
    ];
    let state = ReplyState::Done(Outcome::Answered { worked: Duration::from_secs(9), plan: None, thoughts: 0 });
    let body = "Added under Unreleased: \"Settings has a dark-mode toggle (System, Light, Dark). System is the default.\"";
    let reply = Reply { provider: "Claude".into(), model: "Sonnet 5.5".into(), at: time(15, 12), steps, body: body.into(), state, suggestions: Vec::new(), thoughts: Vec::new() };
    let ask = Message { text: "Now write the changelog line.".into(), at: time(15, 12) };
    Transcript::with_turns(head, vec![Turn { id: TurnId(1), ask, reply: Some(reply) }])
}

fn time(hour: u8, minute: u8) -> ClockTime {
    ClockTime::new(hour, minute).unwrap_or_else(|| panic!("a sample time out of range"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::mentions::{hit, Slash};

    #[test]
    fn the_registry_is_the_designs_58_plus_btw_and_re_matches_the_7_the_design_lists() {
        let items = SampleComposing::new(Context::Off, false).items();
        assert_eq!(items.len(), 59);
        let menu = Slash::of(&items, "re", 0);
        assert_eq!(menu.matched, 7, "{:?}", menu.rows.iter().map(|r| &*r.item.name).collect::<Vec<_>>());
        assert_eq!(menu.count_line(), "7 of 59 · commands and skills");
        assert!(items.iter().filter(|i| hit(&i.name, "rewnd").is_some()).count() == 0);
    }

    #[test]
    fn compacting_drops_the_size_and_undo_puts_it_back() {
        let sample = SampleComposing::new(Context::Calm, false);
        let done = block_on(sample.compact(""));
        assert_eq!(done.map(|d| (d.before, d.after)), Ok((296_000, 22_000)));
        assert_eq!(sample.reading().and_then(|r| r.used), Some(22_000));
        assert!(sample.done().is_some());
        assert!(sample.undo());
        assert_eq!(sample.reading().and_then(|r| r.used), Some(296_000));
        assert!(sample.done().is_none());
        assert!(!sample.undo());
    }

    #[test]
    fn a_failed_compacting_changes_nothing() {
        let sample = SampleComposing::new(Context::Calm, true);
        assert_eq!(block_on(sample.compact("")), Err(CompactError::NoSummary("Claude".into())));
        assert_eq!(sample.reading().and_then(|r| r.used), Some(296_000));
        assert!(sample.done().is_none());
    }

    #[test]
    fn the_card_hatches_the_model_that_no_longer_fits() {
        let card = SampleComposing::new(Context::Calm, false).card().expect("a card");
        let last = card.fits.last().expect("a fit");
        assert_eq!(last.reason().as_deref(), Some("needs 320k with the answer"));
        assert_eq!(card.fits.iter().map(|f| f.percent).collect::<Vec<_>>(), [Some(30), Some(59), Some(59), None]);
        assert_eq!(card.parts.iter().map(|(_, n)| n).sum::<u64>(), 296_000);
    }

    /// Runs a future that is already done.
    fn block_on<T>(future: std::pin::Pin<Box<dyn std::future::Future<Output = T>>>) -> T {
        use std::task::{Context, Poll, Waker};
        let mut future = future;
        match future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("the sample answers at once"),
        }
    }
}
