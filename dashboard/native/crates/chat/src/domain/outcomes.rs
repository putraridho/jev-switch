//! Every sentence Chat says about how a turn ended and what is waiting: done, stopped, failed
//! (with a retry), failed over to another provider, no provider free, a provider at its limit
//! (and when it is back), a message that couldn't be sent, queued messages, files dropped on
//! the box or refused, and the loading placeholders.
//!
//! Tone, as on the Usage page: plain, specific, calm; the fact, then what happens next. No
//! error codes. Provider names, window names and reset times come from the Usage page's copy
//! (`flashboard_usage::domain::copy`) and `jev_usage_core::text`, so Chat and Usage never word
//! a reset two ways.

use flashboard_usage::domain::copy::{self, Clock};
use jev_usage_core::ipc::ProviderKey;
use jev_usage_core::meter::WindowKind;
use jev_usage_core::text;

use std::time::Duration;

use super::transcript::{elapsed, Outcome, Reply, Step};

// ---------- Shared words ----------

/// What a line or card means, which picks its mark's colour (never colour alone: the mark
/// and the words say it too).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// Something went wrong or was cut short (alert).
    Fail,
    /// Waiting on a time or on the user (stale).
    Wait,
    /// Neutral (muted).
    Quiet,
}

/// How much an action stands out among its row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Emphasis {
    /// The likely next step.
    Main,
    /// Another way forward.
    Other,
    /// A borderless side action ("Copy details").
    Quiet,
}

/// What pressing an action does; the screen maps each to its use case.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Act {
    /// Send the same message again on the same route.
    Retry,
    /// Send the same message again on this provider.
    RetryOn(ProviderKey),
    /// Copy what went wrong, for a bug report.
    CopyDetails,
    /// Ask the provider to carry on from the partial reply.
    Continue,
    /// Put back the files this turn edited.
    UndoEdits,
    /// Send the kept message by itself at the reset.
    SendAtReset,
    /// Route the kept message again now.
    TryNow,
    /// Open the provider's setup.
    SetUp(ProviderKey),
    /// Open the working-folder picker.
    ChooseFolder,
    /// Open the Usage page.
    OpenUsage,
}

/// A button under a notice.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Action {
    /// What it says.
    pub label: String,
    /// What it does.
    pub act: Act,
    /// How it is drawn.
    pub emphasis: Emphasis,
    /// Lines the action puts back, shown after the label ("+14 −2").
    pub lines: Option<(u32, u32)>,
}

impl Action {
    fn new(label: impl Into<String>, act: Act, emphasis: Emphasis) -> Self {
        Self { label: label.into(), act, emphasis, lines: None }
    }
}

/// The provider's name ("Claude"), as Usage says it.
pub fn name(provider: ProviderKey) -> &'static str {
    copy::name(provider)
}

/// A plan window's name ("5-hour"), as Usage says it.
pub fn window(kind: &WindowKind) -> String {
    text::window_name(kind)
}

/// A quiet spell: "60 s" up to two minutes, then "3 min".
fn spell(seconds: u64) -> String {
    if seconds < 120 {
        format!("{seconds} s")
    } else {
        format!("{} min", seconds / 60)
    }
}

/// "Codex", "Codex and Antigravity", "Codex, Antigravity and DeepSeek".
fn and_list(providers: &[ProviderKey]) -> String {
    match providers {
        [] => String::new(),
        [only] => name(*only).to_owned(),
        [rest @ .., last] => {
            let head: Vec<&str> = rest.iter().map(|p| name(*p)).collect();
            format!("{} and {}", head.join(", "), name(*last))
        }
    }
}

/// "1 turn", "18 turns".
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// When a provider is back, in Usage's words: today shows the time alone ("4:10 PM"), later
/// days keep Usage's day ("tomorrow 2:00 AM", "Thu 2:00 AM", "16 Dec 8:37 AM").
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Back {
    /// Later today: the time alone.
    Today(String),
    /// Another day: the day and the time.
    Later(String),
}

impl Back {
    /// When `at_s` (Unix seconds) is, from `clock`.
    pub fn at(at_s: u64, clock: &Clock<'_>) -> Self {
        let moment = clock.moment(at_s);
        match moment.strip_prefix("today ") {
            Some(time) => Self::Today(time.to_owned()),
            None => Self::Later(moment),
        }
    }

    /// "at 4:10 PM", "tomorrow 2:00 AM".
    pub fn phrase(&self) -> String {
        match self {
            Self::Today(time) => format!("at {time}"),
            Self::Later(moment) => moment.clone(),
        }
    }

    /// "4:10 PM", "tomorrow 2:00 AM".
    pub fn bare(&self) -> &str {
        match self {
            Self::Today(text) | Self::Later(text) => text,
        }
    }
}

// ---------- Status line under a finished turn ----------

/// The line under a turn that did not finish: a mark, a bold headline, the detail in muted
/// text, then its buttons.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatusLine {
    /// "✗" failed, "■" stopped.
    pub mark: &'static str,
    /// The mark's meaning.
    pub tone: Tone,
    /// "Failed after 1m 12s."
    pub headline: String,
    /// What happened and what is kept.
    pub detail: String,
    /// The buttons, the likely one first.
    pub actions: Vec<Action>,
}

/// Why a turn failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// The provider sent nothing for this many seconds.
    Silent {
        /// How long it was quiet.
        seconds: u64,
    },
    /// The provider's program quit before the turn finished.
    Quit,
    /// The provider couldn't be reached.
    Offline,
    /// The provider didn't accept the saved sign-in.
    SignedOut,
}

/// The reason a failed turn gives, for the transcript's `Outcome::Failed`: "Claude stopped
/// answering (no output for 60 s)."
pub fn failure(failure: Failure, provider: ProviderKey) -> String {
    let who = name(provider);
    match failure {
        Failure::Silent { seconds } => format!("{who} stopped answering (no output for {}).", spell(seconds)),
        Failure::Quit => format!("{who} quit before finishing."),
        Failure::Offline => format!("Couldn't reach {who}. Check your connection."),
        Failure::SignedOut => format!("{who} didn't accept the saved sign-in."),
    }
}

/// What the files a cut-short turn changed say: "Nothing was changed.", "The 2 files it
/// changed stay in your folder."
fn changed(files: usize) -> String {
    match files {
        0 => "Nothing was changed.".to_owned(),
        1 => "The 1 file it changed stays in your folder.".to_owned(),
        n => format!("The {n} files it changed stay in your folder."),
    }
}

/// What a failed turn says (the transcript's `Outcome::Failed`): its reason, the files it
/// changed, and another provider free to take the same message.
pub fn failed(reason: &str, worked: Duration, files: usize, retry_on: Option<ProviderKey>) -> StatusLine {
    let mut actions = vec![Action::new("Retry", Act::Retry, Emphasis::Main)];
    if let Some(other) = retry_on {
        actions.push(Action::new(format!("Retry on {}", name(other)), Act::RetryOn(other), Emphasis::Other));
    }
    actions.push(Action::new("Copy details", Act::CopyDetails, Emphasis::Quiet));
    StatusLine {
        mark: "✗",
        tone: Tone::Fail,
        headline: format!("Failed after {}.", elapsed(worked)),
        detail: format!("{reason} {} {RESTORED}", changed(files)),
        actions,
    }
}

/// What a turn the provider declined says (the transcript's `Outcome::Refused`): its reason,
/// and another provider to ask.
pub fn refused(reason: &str, retry_on: Option<ProviderKey>) -> StatusLine {
    StatusLine {
        mark: "■",
        tone: Tone::Quiet,
        headline: "Not answered.".to_owned(),
        detail: format!("{reason} {RESTORED}"),
        actions: retry_on
            .map(|other| Action::new(format!("Ask {}", name(other)), Act::RetryOn(other), Emphasis::Other))
            .into_iter()
            .collect(),
    }
}

/// The provider a retry could go to: the first of `ready` that is not `current`.
pub fn retry_on(ready: &[&str], current: &str) -> Option<ProviderKey> {
    let other = ready.iter().find(|name| !name.eq_ignore_ascii_case(current))?;
    ProviderKey::ALL.into_iter().find(|key| name(*key).eq_ignore_ascii_case(other))
}

/// The line under a reply that did not finish, from how it ended: `None` for an answered
/// or streaming reply, and for a limit (that is a banner, not a line). `ready` names the
/// providers that can take a turn, for "Retry on ...".
pub fn status_of(reply: &Reply, ready: &[&str]) -> Option<StatusLine> {
    let super::transcript::ReplyState::Done(outcome) = &reply.state else { return None };
    let edits: Vec<&str> = reply.steps.iter().filter_map(|s| if let Step::Edit { path, .. } = s { Some(&**path) } else { None }).collect();
    let other = retry_on(ready, &reply.provider);
    match outcome {
        Outcome::Failed { reason, worked } => Some(failed(reason, *worked, edits.len(), other)),
        Outcome::Refused { reason } | Outcome::NoRoute { reason } => Some(refused(reason, other)),
        Outcome::Stopped { .. } => {
            let lines = reply.steps.iter().fold((0, 0), |(a, r), s| match s {
                Step::Edit { added, removed, .. } => (a + added, r + removed),
                _ => (a, r),
            });
            let short = |path: &str| path.rsplit('/').next().unwrap_or(path).to_owned();
            let stop = Stopped { partial: !reply.body.is_empty(), edited: edits.iter().map(|e| short(e)).collect(), lines };
            Some(stopped(&stop))
        }
        Outcome::Answered { .. } | Outcome::LimitHit { .. } => None,
    }
}

/// Said when the message goes back into the box.
const RESTORED: &str = "Your message is back in the box.";

/// A turn the user stopped.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stopped {
    /// Whether some reply had been written.
    pub partial: bool,
    /// The files it edited, by their short name.
    pub edited: Vec<String>,
    /// Lines added and removed by those edits.
    pub lines: (u32, u32),
}

/// What "Continue from here" sends, as its own message in the same session: the model reads
/// its partial reply in the transcript and carries on from it.
pub const CONTINUE: &str = "Continue from where you stopped.";

/// The message a button under a turn sends, given what the turn asked: Retry sends it again,
/// "Continue from here" asks for the rest. `None` for a button that sends nothing.
pub fn sends(act: Act, ask: &str) -> Option<String> {
    match act {
        Act::Retry | Act::RetryOn(_) => Some(ask.to_owned()),
        Act::Continue => Some(CONTINUE.to_owned()),
        Act::CopyDetails | Act::UndoEdits | Act::SendAtReset | Act::TryNow | Act::SetUp(_) | Act::OpenUsage | Act::ChooseFolder => None,
    }
}

/// What a stopped turn says.
pub fn stopped(turn: &Stopped) -> StatusLine {
    let reply = if turn.partial { "The partial reply is kept." } else { "Nothing was written yet." };
    let edits = match turn.edited.as_slice() {
        [] => String::new(),
        [file] => format!(" The edit to {file} stays in your folder."),
        files => format!(" The edits to {} files stay in your folder.", files.len()),
    };
    let mut actions = Vec::new();
    if turn.partial {
        actions.push(Action::new("Continue from here", Act::Continue, Emphasis::Other));
    }
    if !turn.edited.is_empty() {
        let mut undo = Action::new("Undo this turn's edits", Act::UndoEdits, Emphasis::Other);
        undo.lines = Some(turn.lines);
        actions.push(undo);
    }
    StatusLine { mark: "■", tone: Tone::Fail, headline: "Stopped.".to_owned(), detail: format!("{reply}{edits}"), actions }
}

// ---------- Failover mid-turn ----------

/// A provider that ran out mid-turn, and who took over.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailedOver {
    /// Who ran out.
    pub from: ProviderKey,
    /// Which window ran out.
    pub window: WindowKind,
    /// When that window resets (Unix seconds), when known.
    pub resets_at: Option<u64>,
}

/// The note row in the turn's steps: "Claude hit its 5-hour limit mid-turn · back at 4:10 PM".
pub fn failed_over(turn: &FailedOver, clock: &Clock<'_>) -> String {
    let hit = format!("{} hit its {} limit mid-turn", name(turn.from), window(&turn.window));
    match turn.resets_at {
        Some(at) => format!("{hit} · back {}", Back::at(at, clock).phrase()),
        None => hit,
    }
}

/// The route step's note on the provider that took over: "took over from Claude".
pub fn took_over(from: ProviderKey) -> String {
    format!("took over from {}", name(from))
}

// ---------- At its limit (banner above the box) ----------

/// A banner above the box: a mark, one sentence and an optional action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Banner {
    /// "■" waiting, "✗" failed.
    pub mark: &'static str,
    /// The mark's meaning; a failure is announced as an alert.
    pub tone: Tone,
    /// What happened and what happens next.
    pub text: String,
    /// The one button, if any.
    pub action: Option<Action>,
}

/// What the last action on a session came to (a merge's result, what went wrong), kept with
/// the session it was for: another session never shows it, also when the answer came after
/// the person moved to that one.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SessionBanner(Option<(super::sessions::SessionId, Banner)>);

impl SessionBanner {
    /// Says `banner` in `session`, or says nothing there any more with `None`.
    pub fn set(&mut self, session: super::sessions::SessionId, banner: Option<Banner>) {
        self.0 = banner.map(|banner| (session, banner));
    }

    /// The banner `session` shows.
    pub fn of(&self, session: super::sessions::SessionId) -> Option<&Banner> {
        self.0.as_ref().filter(|(said, _)| *said == session).map(|(_, banner)| banner)
    }
}

/// The banner while a provider is at its limit: "Claude is at its limit until 4:10 PM. Auto
/// sends turns to Codex and Antigravity."
pub fn at_limit(provider: ProviderKey, resets_at: Option<u64>, others: &[ProviderKey], clock: &Clock<'_>) -> Banner {
    let until = match resets_at {
        Some(at) => format!(" until {}", Back::at(at, clock).bare()),
        None => String::new(),
    };
    let next = if others.is_empty() {
        "Auto has no other provider to send turns to.".to_owned()
    } else {
        format!("Auto sends turns to {}.", and_list(others))
    };
    Banner {
        mark: "■",
        tone: Tone::Wait,
        text: format!("{} is at its limit{until}. {next}", name(provider)),
        action: Some(Action::new("Usage", Act::OpenUsage, Emphasis::Quiet)),
    }
}

/// The banner for a provider whose limits count its models apart, when some of them are full
/// and the others still take turns: "Antigravity's Claude and GPT models are at their limit
/// until 3:49 PM. Auto still sends turns to its Gemini models."
pub fn models_at_limit(provider: ProviderKey, full: &str, open: &str, resets_at: Option<u64>, clock: &Clock<'_>) -> Banner {
    let until = match resets_at {
        Some(at) => format!(" until {}", Back::at(at, clock).bare()),
        None => String::new(),
    };
    Banner {
        mark: "■",
        tone: Tone::Wait,
        text: format!("{}'s {full} models are at their limit{until}. Auto still sends turns to its {open} models.", name(provider)),
        action: Some(Action::new("Usage", Act::OpenUsage, Emphasis::Quiet)),
    }
}

// ---------- Send error ----------

/// Why a message couldn't be sent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SendError {
    /// An attached file changed or moved after it was attached.
    AttachmentMoved,
    /// The agent wasn't running to take it.
    AgentStopped,
    /// The message couldn't be saved to the session.
    NotSaved,
    /// The agent refused the message or one of its attachments.
    Refused,
    /// Too many messages are already waiting behind the running turn.
    Busy,
    /// The session's folder was moved or deleted (its worktree removed outside the app), so no
    /// provider could start in it.
    FolderGone,
}

/// Why a message to a session whose folder is gone can't go, and what to do.
pub const FOLDER_GONE: &str = "This session's folder was moved or deleted. Choose another folder and the conversation carries on there.";

/// The alert above the box: "Couldn't send. An attachment changed or moved. Your message is
/// still here."
pub fn send_error(error: SendError) -> Banner {
    let why = match error {
        SendError::AttachmentMoved => "An attachment changed or moved.",
        SendError::AgentStopped => "The agent isn't running.",
        SendError::NotSaved => "The session couldn't be saved on this computer.",
        SendError::Refused => "The agent refused the message or an attachment.",
        SendError::Busy => "Too many messages are waiting.",
        SendError::FolderGone => FOLDER_GONE,
    };
    Banner {
        mark: "✗",
        tone: Tone::Fail,
        text: format!("Couldn't send. {why} Your message is still here."),
        // Sending again would fail the same way until another folder is chosen.
        action: Some(match error {
            SendError::FolderGone => Action::new("Choose folder", Act::ChooseFolder, Emphasis::Main),
            _ => Action::new("Retry", Act::Retry, Emphasis::Main),
        }),
    }
}

// ---------- No provider could take the turn ----------

/// Why a provider couldn't take a turn.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Unready {
    /// At its plan window's limit.
    AtLimit {
        /// Which window.
        window: WindowKind,
        /// When it resets (Unix seconds), when known.
        resets_at: Option<u64>,
    },
    /// Not signed in.
    NotSignedIn,
    /// No API key saved.
    NoKey,
    /// Not installed on this computer.
    NotInstalled,
    /// Couldn't be reached.
    Offline,
}

impl Unready {
    /// Whether setting the provider up fixes it.
    fn needs_setup(&self) -> bool {
        matches!(self, Self::NotSignedIn | Self::NoKey | Self::NotInstalled)
    }
}

/// The card shown instead of a reply when no provider is free.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoRoute {
    /// "No provider could take this turn".
    pub title: &'static str,
    /// Each provider and why it couldn't ("at its 5-hour limit · back at 4:10 PM").
    pub reasons: Vec<(&'static str, String)>,
    /// What happens to the message.
    pub kept: String,
    /// The buttons, the likely one first.
    pub actions: Vec<Action>,
}

/// One provider's reason, in a few words.
pub fn unready(reason: &Unready, clock: &Clock<'_>) -> String {
    match reason {
        Unready::AtLimit { window: kind, resets_at } => {
            let limit = format!("at its {} limit", window(kind));
            match resets_at {
                Some(at) => format!("{limit} · back {}", Back::at(*at, clock).phrase()),
                None => limit,
            }
        }
        Unready::NotSignedIn => "not signed in".to_owned(),
        Unready::NoKey => "no API key".to_owned(),
        Unready::NotInstalled => "not installed".to_owned(),
        Unready::Offline => "can't be reached".to_owned(),
    }
}

/// What the card says, given every provider's reason in the rail's order.
pub fn no_route(reasons: &[(ProviderKey, Unready)], clock: &Clock<'_>) -> NoRoute {
    let first_back = reasons
        .iter()
        .filter_map(|(p, r)| match r {
            Unready::AtLimit { resets_at: Some(at), .. } => Some((*at, *p)),
            _ => None,
        })
        .min();
    let mut actions = Vec::new();
    let kept = match first_back {
        Some((at, provider)) => {
            actions.push(Action::new(format!("Send {}", Back::at(at, clock).phrase()), Act::SendAtReset, Emphasis::Main));
            actions.push(Action::new("Try again now", Act::TryNow, Emphasis::Other));
            format!("Your message is kept. It sends by itself when {} is back, or you can try now.", name(provider))
        }
        None => {
            actions.push(Action::new("Try again now", Act::TryNow, Emphasis::Main));
            "Your message is kept. Set up a provider, or try again now.".to_owned()
        }
    };
    if let Some((provider, _)) = reasons.iter().find(|(_, r)| r.needs_setup()) {
        actions.push(Action::new(format!("Set up {}", name(*provider)), Act::SetUp(*provider), Emphasis::Other));
    }
    NoRoute {
        title: "No provider could take this turn",
        reasons: reasons.iter().map(|(p, r)| (name(*p), unready(r, clock))).collect(),
        kept,
        actions,
    }
}

// ---------- Queued messages ----------

/// The queue's heading: "Queued · 2 · sent after this turn, in order".
pub fn queue_title(n: usize) -> String {
    if n == 1 {
        "Queued · 1 · sent after this turn".to_owned()
    } else {
        format!("Queued · {n} · sent after this turn, in order")
    }
}

/// The queue's hint at wider sizes.
pub const QUEUE_HINT: &str = "Esc stops the turn and sends the first now";
/// A queued message's edit action.
pub const QUEUE_EDIT: &str = "Edit";
/// A queued message's remove action, as its accessible name.
pub const QUEUE_REMOVE: &str = "Remove from queue";

/// The box's placeholder while a turn runs: "Claude is working. You can write the next
/// message."
pub fn busy_placeholder(provider: ProviderKey) -> String {
    format!("{} is working. You can write the next message.", name(provider))
}

// ---------- Files refused ----------

/// The status line under refused chips: "3 files can't be sent and will be left out. Send
/// still works with the rest."
pub fn refusals(refused: usize, kept: usize) -> String {
    let left_out = if refused == 1 {
        "1 file can't be sent and will be left out.".to_owned()
    } else {
        format!("{refused} files can't be sent and will be left out.")
    };
    if kept == 0 {
        format!("{left_out} Send still works with your message.")
    } else {
        format!("{left_out} Send still works with the rest.")
    }
}

// ---------- Loading ----------

/// The sessions list's accessible name while it loads.
pub const LOADING_SESSIONS: &str = "Loading sessions";

/// The line while a session opens: "Opening “Fix flaky watch test on macOS”".
pub fn opening(title: &str) -> String {
    format!("Opening “{title}”")
}

/// The line under the placeholders: "Reading 18 turns from the shared history…".
pub fn reading(turns: usize) -> String {
    format!("Reading {} from the shared history…", count(turns, "turn", "turns"))
}

/// The widths of the placeholder lines while a session opens, as fractions of the column.
pub const OPENING_LINES: [f32; 4] = [0.92, 0.7, 0.84, 0.5];
/// The widths of the sessions list's placeholder titles; each has a 40% meta line under it.
pub const SESSION_LINES: [f32; 6] = [0.8, 0.6, 0.9, 0.5, 0.7, 0.65];

// ---------- Overlay ----------

/// The rail's overlay title at medium widths.
pub const THIS_SESSION: &str = "This session";
/// An overlay's close button, as its accessible name.
pub const CLOSE: &str = "Close";

#[cfg(test)]
mod tests {
    use super::*;
    use flashboard_usage::infrastructure::fixture::{Jakarta, NOW_MS};
    use jev_usage_core::ipc::HourCycle;
    use jev_usage_core::time::UnixMillis;

    #[test]
    fn a_session_banner_shows_only_in_the_session_it_was_for() {
        use super::super::sessions::SessionId;
        let mut said = SessionBanner::default();
        let merged = Banner { mark: "✓", tone: Tone::Quiet, text: "Merged feat/x into main.".into(), action: None };
        said.set(SessionId(1), Some(merged.clone()));
        assert_eq!(said.of(SessionId(1)), Some(&merged));
        assert_eq!(said.of(SessionId(2)), None, "another session, or a new one, does not show it");
        said.set(SessionId(2), None);
        assert_eq!(said.of(SessionId(1)), None, "an action elsewhere replaces it");
    }

    fn clock() -> Clock<'static> {
        Clock { now: UnixMillis(NOW_MS), local: &Jakarta, hour: HourCycle::H12 }
    }

    /// The design's reset: 4:10 PM, 1h 54m after the fixture's 2:16 PM.
    fn at_410() -> u64 {
        NOW_MS / 1000 + 3600 + 54 * 60
    }

    #[test]
    fn failed_names_cause_and_offers_retry() {
        let reason = failure(Failure::Silent { seconds: 60 }, ProviderKey::Claude);
        let line = failed(&reason, Duration::from_secs(72), 0, Some(ProviderKey::Codex));
        assert_eq!(line.headline, "Failed after 1m 12s.");
        assert_eq!(
            line.detail,
            "Claude stopped answering (no output for 60 s). Nothing was changed. Your message is back in the box."
        );
        let labels: Vec<&str> = line.actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, ["Retry", "Retry on Codex", "Copy details"]);
        assert_eq!(line.actions[1].act, Act::RetryOn(ProviderKey::Codex));
        assert_eq!(sends(line.actions[1].act, "fix the header").as_deref(), Some("fix the header"), "Retry sends the message again");
        assert_eq!(sends(line.actions[2].act, "fix the header"), None, "Copy details sends nothing");
        assert_eq!(failure(Failure::Silent { seconds: 300 }, ProviderKey::Codex), "Codex stopped answering (no output for 5 min).");
        assert_eq!(refused("Claude can't help with that.", None).detail, "Claude can't help with that. Your message is back in the box.");
    }

    #[test]
    fn stopped_keeps_partial_and_edits() {
        let line = stopped(&Stopped { partial: true, edited: vec!["Settings.svelte".into()], lines: (14, 2) });
        assert_eq!(line.headline, "Stopped.");
        assert_eq!(line.detail, "The partial reply is kept. The edit to Settings.svelte stays in your folder.");
        assert_eq!(line.actions.len(), 2);
        assert_eq!(line.actions[1].lines, Some((14, 2)));
        let bare = stopped(&Stopped { partial: false, edited: vec![], lines: (0, 0) });
        assert_eq!(sends(line.actions[0].act, "fix the header").as_deref(), Some(CONTINUE), "Continue asks for the rest");
        assert!(bare.actions.is_empty());
    }

    #[test]
    fn limits_use_usage_reset_words() {
        let c = clock();
        let over = FailedOver { from: ProviderKey::Claude, window: WindowKind::FiveHour, resets_at: Some(at_410()) };
        assert_eq!(failed_over(&over, &c), "Claude hit its 5-hour limit mid-turn · back at 4:10 PM");
        assert_eq!(took_over(ProviderKey::Claude), "took over from Claude");
        let banner = at_limit(ProviderKey::Claude, Some(at_410()), &[ProviderKey::Codex, ProviderKey::Antigravity], &c);
        assert_eq!(banner.text, "Claude is at its limit until 4:10 PM. Auto sends turns to Codex and Antigravity.");
        let tomorrow = NOW_MS / 1000 + 14 * 3600;
        assert_eq!(Back::at(tomorrow, &c).phrase(), "tomorrow 4:16 AM");
        assert_eq!(at_limit(ProviderKey::Codex, None, &[], &c).text, "Codex is at its limit. Auto has no other provider to send turns to.");
    }

    #[test]
    fn no_route_lists_reasons_and_first_reset() {
        let c = clock();
        let five = WindowKind::FiveHour;
        let card = no_route(
            &[
                (ProviderKey::Claude, Unready::AtLimit { window: five.clone(), resets_at: Some(at_410()) }),
                (ProviderKey::Codex, Unready::AtLimit { window: five, resets_at: Some(at_410() + 90 * 60) }),
                (ProviderKey::Antigravity, Unready::NotSignedIn),
                (ProviderKey::DeepSeek, Unready::NoKey),
                (ProviderKey::Grok, Unready::NotInstalled),
            ],
            &c,
        );
        assert_eq!(card.reasons[0], ("Claude", "at its 5-hour limit · back at 4:10 PM".to_owned()));
        assert_eq!(card.reasons[1].1, "at its 5-hour limit · back at 5:40 PM");
        assert_eq!(card.reasons[4].1, "not installed");
        assert_eq!(card.kept, "Your message is kept. It sends by itself when Claude is back, or you can try now.");
        let labels: Vec<&str> = card.actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, ["Send at 4:10 PM", "Try again now", "Set up Antigravity"]);
    }

    #[test]
    fn a_turn_no_provider_took_says_so_in_a_line_when_no_card_can_be_drawn() {
        let mut reply = Reply::routed(
            super::super::transcript::Route { provider: "Claude".into(), model: "".into(), why: "".into() },
            super::super::transcript::ClockTime::default(),
        );
        reply.state = super::super::transcript::ReplyState::Done(Outcome::NoRoute { reason: "No provider can take this turn.".into() });
        let line = status_of(&reply, &["Codex"]).expect("a line");
        assert_eq!((line.headline.as_str(), line.mark), ("Not answered.", "■"));
        assert!(line.detail.starts_with("No provider can take this turn."));
        assert_eq!(line.actions.first().map(|a| a.label.as_str()), Some("Ask Codex"));
    }

    #[test]
    fn every_send_error_keeps_the_message_and_offers_a_retry() {
        for error in [SendError::AttachmentMoved, SendError::AgentStopped, SendError::NotSaved, SendError::Refused, SendError::Busy] {
            let banner = send_error(error);
            assert!(banner.text.starts_with("Couldn't send. ") && banner.text.ends_with("Your message is still here."), "{error:?}");
            assert_eq!(banner.tone, Tone::Fail);
            assert_eq!(banner.action.as_ref().map(|a| (a.label.as_str(), a.act)), Some(("Retry", Act::Retry)));
        }
        assert_eq!(send_error(SendError::Busy).text, "Couldn't send. Too many messages are waiting. Your message is still here.");
    }

    #[test]
    fn a_gone_folder_offers_the_picker_not_a_retry() {
        let banner = send_error(SendError::FolderGone);
        assert_eq!(banner.text, format!("Couldn't send. {FOLDER_GONE} Your message is still here."));
        assert_eq!(banner.action.as_ref().map(|a| a.act), Some(Act::ChooseFolder), "sending again would fail the same way");
    }

    #[test]
    fn send_error_keeps_the_draft() {
        assert_eq!(
            send_error(SendError::AttachmentMoved).text,
            "Couldn't send. An attachment changed or moved. Your message is still here."
        );
    }

    #[test]
    fn queue_refusals_and_loading() {
        assert_eq!(queue_title(2), "Queued · 2 · sent after this turn, in order");
        assert_eq!(queue_title(1), "Queued · 1 · sent after this turn");
        assert_eq!(busy_placeholder(ProviderKey::Claude), "Claude is working. You can write the next message.");
        assert_eq!(refusals(3, 1), "3 files can't be sent and will be left out. Send still works with the rest.");
        assert_eq!(opening("Fix flaky watch test on macOS"), "Opening “Fix flaky watch test on macOS”");
        assert_eq!(reading(18), "Reading 18 turns from the shared history…");
        assert_eq!(reading(1), "Reading 1 turn from the shared history…");
    }

    #[test]
    fn a_failed_reply_says_so_and_offers_another_provider() {
        use crate::domain::transcript::{ReplyState, Route};
        let route = Route { provider: "Claude".into(), model: "Sonnet 5.5".into(), why: "".into() };
        let mut reply = Reply::routed(route, super::super::transcript::ClockTime::new(14, 18).expect("a time"));
        assert_eq!(status_of(&reply, &["Claude", "Codex"]), None);
        reply.state = ReplyState::Done(Outcome::Failed { reason: failure(Failure::Silent { seconds: 60 }, ProviderKey::Claude).into(), worked: Duration::from_secs(72) });
        let line = status_of(&reply, &["Claude", "Codex"]).expect("a status line");
        assert_eq!(line.headline, "Failed after 1m 12s.");
        assert_eq!(line.detail, "Claude stopped answering (no output for 60 s). Nothing was changed. Your message is back in the box.");
        let labels: Vec<&str> = line.actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, ["Retry", "Retry on Codex", "Copy details"]);
        assert_eq!(retry_on(&["Claude"], "Claude"), None);
    }
}
