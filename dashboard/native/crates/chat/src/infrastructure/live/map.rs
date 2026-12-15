//! The chat service's state as Chat's domain: the open session's transcript (turns, steps,
//! streaming text, how each turn ended), what it changed and spent, the tool call or
//! question waiting for you, and the queue. Pure: the service's wire types come in, domain
//! values come out; times come from [`Stamps`], which the caller keeps as events arrive.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jev_chat_core::ipc::{ChatMessage, ChatRole, ChatSessionState, ChatToolCall, ChatTurnStatus};
use jev_usage_core::text::provider_name;

use super::{catalog, clock, elicit, sessions};
use crate::application::ports::Standing;
use crate::domain::pick::Catalog;
use crate::domain::permission::Waiting;
use crate::domain::question::Question;
use crate::domain::room::{FileChange, Footprint};
use crate::domain::steps::{self, EditDiff, Ending, ToolCall};
use crate::domain::thoughts;
use crate::domain::transcript::{
    ClockTime, Command, CommandState, Message, Outcome, Reply, ReplyState, Route, SentFile, SessionHead, Step, Text, Transcript, Turn, TurnId,
};

/// The longest thought the "Thinking" line quotes.
const THOUGHT_CHARS: usize = 140;

/// When messages were sent and how long turns took. A message from a saved session carries
/// both; a live one carries neither, so the adapter notes when it first saw it and how long
/// the service was busy.
#[derive(Debug, Default)]
pub struct Stamps {
    seen: HashMap<u64, ClockTime>,
    took: HashMap<u64, Duration>,
    started: Option<Instant>,
    busy: bool,
}

impl Stamps {
    /// Notes `state` as seen at `at` on the clock and `now` on the monotonic one; `saved`
    /// reads a message's own time (milliseconds since the epoch) on the clock.
    pub fn observe(&mut self, state: &ChatSessionState, at: ClockTime, saved: &dyn Fn(u64) -> ClockTime, now: Instant) {
        if state.busy && !self.busy {
            self.started = Some(now);
        }
        self.busy = state.busy;
        for message in &state.messages {
            if self.seen.contains_key(&message.id) {
                continue;
            }
            self.seen.insert(message.id, message.at_ms.map_or(at, saved));
            if message.role == ChatRole::Assistant {
                let live = self.started.take().map(|started| now.saturating_duration_since(started));
                if let Some(took) = message.took_ms.map(Duration::from_millis).or(live) {
                    self.took.insert(message.id, took);
                }
            }
        }
        for queued in &state.queued {
            self.seen.entry(queued.id).or_insert(at);
        }
        if state.busy && self.started.is_none() {
            self.started = Some(now);
        }
    }

    /// How long the live turn has run at `now`.
    pub fn elapsed(&self, now: Instant) -> Duration {
        self.started.map_or(Duration::ZERO, |started| now.saturating_duration_since(started))
    }

    fn at(&self, id: u64) -> ClockTime {
        self.seen.get(&id).copied().unwrap_or_default()
    }
}

/// Everything the live adapter hands the screen, built off the UI thread and shared.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    /// The open session.
    pub transcript: Arc<Transcript>,
    /// The folder it works in, as the service has it.
    pub folder: Text,
    /// The folder it worked in before, now gone (its worktree was removed), as shown.
    pub gone: Option<Text>,
    /// What it has changed and spent.
    pub footprint: Footprint,
    /// The providers that answered its turns, oldest first.
    pub recent: Vec<Text>,
    /// The tool call waiting for you.
    pub waiting: Option<Waiting>,
    /// The MCP question waiting for you.
    pub question: Option<Question>,
    /// The ids of the queued messages, next first.
    pub queue: Vec<u64>,
    /// Whether a turn runs.
    pub busy: bool,
    /// The mode, Orchestrate switch and pin the service keeps.
    pub standing: Standing,
    /// The providers, their models and the pin, for the picker.
    pub catalog: Catalog,
    /// What the last answered turn's request held, in tokens (its input and what it read from
    /// the cache); `None` until a turn reports it.
    pub context: Option<u64>,
}

/// The first line of `text`, cut to `max` characters with an ellipsis.
fn first_line(text: &str, max: usize) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    if line.chars().count() <= max {
        line.to_owned()
    } else {
        let mut short: String = line.chars().take(max).collect();
        short.push('…');
        short
    }
}

/// The last non-empty line of the streamed reasoning: what the agent is thinking now.
fn latest_thought(thinking: &str) -> Option<Text> {
    let line = thoughts::latest(thinking)?;
    Some(Text::from(first_line(&line, THOUGHT_CHARS)))
}

fn tool_calls(calls: &[ChatToolCall]) -> Vec<ToolCall> {
    calls
        .iter()
        .map(|call| ToolCall {
            summary: call.summary.as_str().into(),
            ok: call.ok,
            output: call.output_preview.as_deref().unwrap_or("").into(),
            edit: call.edit.as_ref().map(|edit| EditDiff {
                path: edit.path.as_str().into(),
                added: u32::try_from(edit.added.len()).unwrap_or(u32::MAX),
                removed: u32::try_from(edit.removed.len()).unwrap_or(u32::MAX),
            }),
        })
        .collect()
}

fn route_of(message: &ChatMessage) -> Route {
    Route {
        provider: message.provider.map_or("Agent", provider_name).into(),
        model: message.model.as_deref().unwrap_or("").into(),
        why: message.route_reason.as_deref().unwrap_or("").into(),
    }
}

/// The last paragraph of `text` and what comes before it. The service keeps what a stopped
/// or failed turn had streamed, then its own sentence.
fn split_last_paragraph(text: &str) -> (&str, &str) {
    let text = text.trim_end();
    match text.rfind("\n\n") {
        Some(at) => (text[..at].trim_end(), text[at..].trim()),
        None => ("", text),
    }
}

/// The finished reply to a turn, from the assistant's message.
fn finished(message: &ChatMessage, stamps: &Stamps) -> Reply {
    let route = route_of(message);
    let ending = match message.status {
        ChatTurnStatus::Answered => Ending::Answered,
        ChatTurnStatus::Cancelled => Ending::Stopped,
        ChatTurnStatus::Failed | ChatTurnStatus::NoRoute => Ending::Failed,
    };
    let mut steps = vec![Step::Route(route.clone())];
    steps.extend(steps::steps(&tool_calls(&message.tool_calls), ending));
    let worked = stamps.took.get(&message.id).copied().unwrap_or_default();
    let thought_list = thoughts::split(message.thinking.as_deref().unwrap_or_default());
    let thoughts = u32::try_from(thought_list.len()).unwrap_or(u32::MAX);
    let (body, outcome) = match message.status {
        ChatTurnStatus::Answered => (message.content.clone(), Outcome::Answered { worked, plan: None, thoughts }),
        ChatTurnStatus::Failed => {
            let (partial, reason) = split_last_paragraph(&message.content);
            (partial.to_owned(), Outcome::Failed { reason: first_line(reason, 400).into(), worked })
        }
        ChatTurnStatus::Cancelled => {
            let (partial, _) = split_last_paragraph(&message.content);
            (partial.to_owned(), Outcome::Stopped { worked })
        }
        ChatTurnStatus::NoRoute => (String::new(), Outcome::NoRoute { reason: message.content.trim().into() }),
    };
    Reply {
        provider: route.provider,
        model: route.model,
        at: stamps.at(message.id),
        steps,
        body,
        state: ReplyState::Done(outcome),
        suggestions: Vec::new(),
        thoughts: thought_list,
    }
}

/// The reply streaming now; `None` until the router has picked a provider.
fn streaming(state: &ChatSessionState, ask_at: ClockTime, stamps: &Stamps, now: Instant) -> Option<Reply> {
    let info = state.active_route.as_ref()?;
    let route = Route { provider: provider_name(info.provider).into(), model: info.model.as_str().into(), why: info.reason.as_str().into() };
    let mut rows = vec![Step::Route(route.clone())];
    rows.extend(steps::steps(&tool_calls(&state.streaming_tools), Ending::Live));
    if state.pending_permission.is_some() {
        // The call waiting for you is the last one that has not reported yet.
        if let Some(Step::Run(command)) = rows.iter_mut().rev().find(|row| matches!(row, Step::Run(Command { state: CommandState::Running, .. }))) {
            command.state = CommandState::WaitingForYou;
        }
    }
    Some(Reply {
        provider: route.provider,
        model: route.model,
        at: ask_at,
        steps: rows,
        body: state.streaming_text.clone(),
        state: ReplyState::Streaming { thought: latest_thought(&state.streaming_thinking), elapsed: stamps.elapsed(now) },
        suggestions: Vec::new(),
        thoughts: Vec::new(),
    })
}

/// The turns of the session: each message you sent, with the reply that came back.
fn turns(state: &ChatSessionState, stamps: &Stamps, now: Instant) -> Vec<Turn> {
    let mut turns = Vec::new();
    let mut ask: Option<&ChatMessage> = None;
    let message = |ask: &ChatMessage| Message { text: ask.content.as_str().into(), at: stamps.at(ask.id) };
    for entry in &state.messages {
        match entry.role {
            ChatRole::User => {
                if let Some(unanswered) = ask.replace(entry) {
                    turns.push(Turn { id: TurnId(unanswered.id), ask: message(unanswered), reply: None });
                }
            }
            ChatRole::Assistant => {
                if let Some(asked) = ask.take() {
                    turns.push(Turn { id: TurnId(asked.id), ask: message(asked), reply: Some(finished(entry, stamps)) });
                }
            }
            ChatRole::System => {}
        }
    }
    if let Some(asked) = ask {
        let reply = state.busy.then(|| streaming(state, stamps.at(asked.id), stamps, now)).flatten();
        turns.push(Turn { id: TurnId(asked.id), ask: message(asked), reply });
    }
    turns
}

/// The files each message you sent carried, by its turn (a turn's id is its message's).
fn sent_files(state: &ChatSessionState) -> impl Iterator<Item = (TurnId, Vec<SentFile>)> + '_ {
    state.messages.iter().filter(|m| m.role == ChatRole::User && !m.attachments.is_empty()).map(|m| (TurnId(m.id), m.attachments.iter().map(sent_file).collect()))
}

/// An attachment as its chip shows it.
fn sent_file(a: &jev_chat_core::ipc::ChatAttachment) -> SentFile {
    SentFile {
        path: Arc::from(std::path::Path::new(&a.path)),
        name: a.name.as_str().into(),
        // A session reopened from disk carries no size (0): the chip says nothing then.
        bytes: (a.bytes > 0).then_some(a.bytes),
        lines: a.lines.map(|n| u32::try_from(n).unwrap_or(u32::MAX)),
    }
}

/// What the session has changed and spent: each file edited (first change first) with its
/// line counts, and the tokens its replies used.
fn footprint(state: &ChatSessionState) -> Footprint {
    let mut changes: Vec<FileChange> = Vec::new();
    let root = state.workspace.trim_end_matches('/');
    let short = |path: &str| -> Text { path.strip_prefix(root).map_or(path, |rest| rest.trim_start_matches('/')).into() };
    let mut note = |path: &str, added: u32, removed: u32| {
        let path = short(path);
        match changes.iter_mut().find(|change| change.path == path) {
            Some(change) => {
                change.added += added;
                change.removed += removed;
            }
            None => changes.push(FileChange { path, added, removed }),
        }
    };
    let (mut tokens_in, mut tokens_out) = (0_u64, 0_u64);
    for message in &state.messages {
        for call in &message.tool_calls {
            if let Some(edit) = &call.edit {
                note(&edit.path, u32::try_from(edit.added.len()).unwrap_or(u32::MAX), u32::try_from(edit.removed.len()).unwrap_or(u32::MAX));
            }
        }
        if let Some(usage) = &message.usage {
            tokens_in = tokens_in.saturating_add(usage.input_tokens);
            tokens_out = tokens_out.saturating_add(usage.output_tokens);
        }
    }
    Footprint { changes, tokens_in, tokens_out }
}

/// The open session, as Chat's screen reads it. `home` writes the folder as `~`.
pub fn snapshot(state: &ChatSessionState, stamps: &Stamps, now: Instant, home: Option<&str>) -> Snapshot {
    let first = state.messages.iter().find(|m| m.role == ChatRole::User);
    let id = state.session_path.as_deref().map_or_else(|| sessions::id_of_chat(state.chat_id), sessions::id_of_path);
    let title = state.title.as_deref().map(Text::from).or_else(|| first.map(|m| Text::from(first_line(&m.content, 60))));
    let head = SessionHead {
        id,
        title: title.clone(),
        started: first.map(|m| stamps.at(m.id)),
        folder: clock::tilde(&state.workspace, home).into(),
    };
    let queued = state.queued.iter().map(|q| Message { text: q.prompt.as_str().into(), at: stamps.at(q.id) });
    let transcript = Transcript::with_turns(head, turns(state, stamps, now)).with_queue(queued)
        .with_queued_files(state.queued.iter().map(|q| q.attachments.iter().map(sent_file).collect()))
        .with_files(sent_files(state));
    Snapshot {
        transcript: Arc::new(transcript),
        folder: state.workspace.as_str().into(),
        gone: state.gone_folder.as_deref().map(|gone| clock::tilde(gone, home).into()),
        footprint: footprint(state),
        recent: state.messages.iter().filter(|m| m.role == ChatRole::Assistant).filter_map(|m| m.provider).map(|p| Text::from(provider_name(p))).collect(),
        waiting: state.pending_permission.as_ref().map(elicit::waiting),
        question: state.pending_elicitation.as_ref().map(elicit::question),
        queue: state.queued.iter().map(|q| q.id).collect(),
        busy: state.busy,
        standing: catalog::standing(state.mode, &state.pin, state.orchestrate),
        catalog: catalog::catalog(&state.pin, &state.providers, &state.models),
        context: state.messages.iter().rev().filter(|m| m.role == ChatRole::Assistant).find_map(|m| m.usage.as_ref()).and_then(|u| u.context_tokens),
    }
}

#[cfg(test)]
mod tests {
    use jev_chat_core::ipc::{ChatEdit, ChatPermissionPrompt, ChatQueuedMessage, ChatRouteInfo, ChatUsage};
    use jev_usage_core::provider::ProviderKey;

    use super::*;
    use crate::domain::transcript::Tone;

    fn state(messages: Vec<ChatMessage>) -> ChatSessionState {
        let mut state = ChatSessionState::fresh("/home/r/src/jev-switch".into(), Vec::new(), Default::default());
        state.messages = messages;
        state
    }

    fn user(id: u64, text: &str) -> ChatMessage {
        ChatMessage {
            id,
            role: ChatRole::User,
            content: text.into(),
            provider: None,
            model: None,
            route_reason: None,
            tool_calls: Vec::new(),
            thinking: None,
            changed_files: Vec::new(),
            status: ChatTurnStatus::Answered,
            usage: None,
            attachments: Vec::new(),
            at_ms: None,
            took_ms: None,
        }
    }

    fn assistant(id: u64, text: &str, status: ChatTurnStatus) -> ChatMessage {
        ChatMessage {
            role: ChatRole::Assistant,
            provider: Some(ProviderKey::Claude),
            model: Some("sonnet-5.5".into()),
            route_reason: Some("feature change".into()),
            status,
            ..user(id, text)
        }
    }

    fn route() -> ChatRouteInfo {
        ChatRouteInfo { provider: ProviderKey::Codex, model: "gpt-6".into(), task: "review".into(), reason: "review · first turn".into(), switched_provider: false }
    }

    fn call(summary: &str, ok: Option<bool>) -> ChatToolCall {
        ChatToolCall { summary: summary.into(), ok, output_preview: None, edit: None }
    }

    fn build(state: &ChatSessionState) -> Snapshot {
        let mut stamps = Stamps::default();
        let now = Instant::now();
        stamps.observe(state, ClockTime::new(14, 18).unwrap_or_default(), &|_| ClockTime::default(), now);
        snapshot(state, &stamps, now, Some("/home/r"))
    }

    #[test]
    fn the_files_a_message_carried_stay_on_its_turn() {
        let file = |path: &str| jev_chat_core::ipc::ChatAttachment { name: path.rsplit('/').next().unwrap_or(path).into(), path: path.into(), kind: jev_chat_core::ipc::ChatAttachmentKind::Image, bytes: 10, lines: None };
        let mut asked = user(1, "");
        asked.attachments = vec![file("/tmp/a.png"), file("/tmp/b.mov")];
        let t = build(&state(vec![asked, assistant(2, "Seen.", ChatTurnStatus::Answered), user(3, "next")])).transcript;
        let names: Vec<_> = t.files(TurnId(1)).iter().map(|f| (f.path.to_string_lossy().into_owned(), f.name.to_string(), f.bytes)).collect();
        assert_eq!(names, [("/tmp/a.png".to_owned(), "a.png".to_owned(), Some(10)), ("/tmp/b.mov".to_owned(), "b.mov".to_owned(), Some(10))]);
        assert!(t.files(TurnId(3)).is_empty());
    }

    #[test]
    fn an_answered_turn_is_a_message_and_its_reply() {
        let mut reply = assistant(2, "Done: all 12 pass.", ChatTurnStatus::Answered);
        reply.tool_calls = vec![call("Read a.rs", Some(true)), call("Bash cargo test", Some(true))];
        reply.thinking = Some("hmm".into());
        reply.usage = Some(ChatUsage {
            input_tokens: 4212,
            output_tokens: 612,
            cache_read_tokens: 0,
            context_tokens: Some(4212),
            context_window: Some(200_000),
        });
        let mut s = state(vec![user(1, "Run the tests"), reply]);
        s.title = Some("Run the tests".into());
        let built = build(&s);
        let transcript = &built.transcript;
        assert_eq!(transcript.title(), "Run the tests");
        assert_eq!(transcript.head().folder.as_ref(), "~/src/jev-switch");
        assert_eq!(transcript.turns().len(), 1);
        let turn = &transcript.turns()[0];
        assert_eq!(&*turn.ask.text, "Run the tests");
        let reply = turn.reply.as_ref().expect("a reply");
        assert_eq!(&*reply.provider, "Claude");
        assert_eq!(reply.steps.len(), 3);
        assert!(matches!(reply.state, ReplyState::Done(Outcome::Answered { thoughts: 1, .. })));
        assert_eq!(reply.body, "Done: all 12 pass.");
        assert!(!transcript.is_live());
        assert_eq!((built.footprint.tokens_in, built.footprint.tokens_out), (4212, 612));
        assert_eq!(built.recent, vec![Text::from("Claude")]);
    }

    #[test]
    fn an_untitled_session_is_named_by_its_first_message() {
        let built = build(&state(vec![user(1, "Please review\nthe second line"), assistant(2, "ok", ChatTurnStatus::Answered)]));
        assert_eq!(built.transcript.title(), "Please review");
        let empty = build(&state(Vec::new()));
        assert!(empty.transcript.is_empty());
        assert_eq!(empty.transcript.title(), "New session");
    }

    #[test]
    fn a_running_turn_streams_once_routed_and_waits_for_a_call() {
        let mut s = state(vec![user(1, "Review it")]);
        s.busy = true;
        let before_route = build(&s);
        assert!(before_route.transcript.is_live());
        assert!(before_route.transcript.turns()[0].reply.is_none());
        s.active_route = Some(route());
        s.streaming_text = "Reading the diff".into();
        s.streaming_thinking = "first\nChecking the modal".into();
        s.streaming_tools = vec![call("Read a.rs", None), call("Bash pnpm test", None)];
        let streaming = build(&s);
        let reply = streaming.transcript.turns()[0].reply.as_ref().expect("routed");
        assert_eq!(&*reply.provider, "Codex");
        assert_eq!(reply.body, "Reading the diff");
        assert!(matches!(&reply.state, ReplyState::Streaming { thought: Some(t), .. } if &**t == "first Checking the modal"));
        assert!(matches!(&reply.steps[2], Step::Run(Command { state: CommandState::Running, .. })));
        s.pending_permission = Some(ChatPermissionPrompt {
            request_id: "perm_1".into(),
            tool: "Bash".into(),
            summary: "pnpm test".into(),
            blocked_path: None,
            can_always: true,
            always_label: Some("pnpm test".into()),
            edit: None,
        });
        let waiting = build(&s);
        let reply = waiting.transcript.turns()[0].reply.as_ref().expect("routed");
        assert_eq!(reply.waiting_command().map(|c| c.tone()), Some(Tone::Wait));
        assert!(waiting.waiting.is_some());
    }

    #[test]
    fn a_turn_ends_failed_stopped_or_refused() {
        let failed = build(&state(vec![user(1, "a"), assistant(2, "partial text\n\nClaude went quiet for a minute.", ChatTurnStatus::Failed)]));
        let reply = failed.transcript.turns()[0].reply.as_ref().expect("a reply");
        assert_eq!(reply.body, "partial text");
        assert!(matches!(&reply.state, ReplyState::Done(Outcome::Failed { reason, .. }) if &**reason == "Claude went quiet for a minute."));
        assert_eq!(failed.transcript.restored_draft(), Some("a"));
        let stopped = build(&state(vec![user(1, "a"), assistant(2, "Stopped.", ChatTurnStatus::Cancelled)]));
        assert!(matches!(&stopped.transcript.turns()[0].reply.as_ref().expect("a reply").state, ReplyState::Done(Outcome::Stopped { .. })));
        let refused = build(&state(vec![user(1, "a"), assistant(2, "No provider can take this.", ChatTurnStatus::NoRoute)]));
        assert!(matches!(&refused.transcript.turns()[0].reply.as_ref().expect("a reply").state, ReplyState::Done(Outcome::NoRoute { reason }) if reason.starts_with("No provider")));
    }

    #[test]
    fn queued_messages_wait_in_order_with_their_ids() {
        let mut s = state(vec![user(1, "first")]);
        s.busy = true;
        let shot = jev_chat_core::ipc::ChatAttachment { name: "shot.png".into(), path: "/tmp/shot.png".into(), kind: jev_chat_core::ipc::ChatAttachmentKind::Image, bytes: 5, lines: None };
        s.queued = vec![ChatQueuedMessage { id: 7, prompt: "second".into(), attachments: Vec::new() }, ChatQueuedMessage { id: 9, prompt: "third".into(), attachments: vec![shot] }];
        let built = build(&s);
        let texts: Vec<&str> = built.transcript.queued().map(|m| &*m.text).collect();
        assert_eq!(texts, ["second", "third"]);
        assert_eq!(built.queue, [7, 9]);
        assert!(built.transcript.queued_files(1).is_empty());
        assert_eq!(built.transcript.queued_files(2).iter().map(|f| &*f.name).collect::<Vec<_>>(), ["shot.png"], "a queued message keeps its files");
    }

    #[test]
    fn edits_add_up_per_file_and_use_the_folders_short_paths() {
        let mut reply = assistant(2, "ok", ChatTurnStatus::Answered);
        let edit = |path: &str, added: usize, removed: usize| ChatToolCall {
            summary: format!("Edit {path}"),
            ok: Some(true),
            output_preview: None,
            edit: Some(ChatEdit { path: path.into(), removed: vec!["-".into(); removed], added: vec!["+".into(); added] }),
        };
        reply.tool_calls = vec![edit("/home/r/src/jev-switch/a.rs", 3, 1), edit("/home/r/src/jev-switch/a.rs", 2, 0), edit("/elsewhere/b.rs", 1, 1)];
        let built = build(&state(vec![user(1, "x"), reply]));
        let paths: Vec<(&str, u32, u32)> = built.footprint.changes.iter().map(|c| (&*c.path, c.added, c.removed)).collect();
        assert_eq!(paths, [("a.rs", 5, 1), ("/elsewhere/b.rs", 1, 1)]);
    }

    #[test]
    fn a_reopened_session_keeps_when_each_message_was_sent_and_how_long_it_took() {
        let mut ask = user(1, "go");
        ask.at_ms = Some(1_000);
        let mut reply = assistant(2, "ok", ChatTurnStatus::Answered);
        reply.at_ms = Some(61_000);
        reply.took_ms = Some(2_000);
        let s = state(vec![ask, reply]);
        let mut stamps = Stamps::default();
        let now = Instant::now();
        let saved = |ms: u64| ClockTime::new(9, u8::try_from(ms / 60_000).unwrap_or(0)).unwrap_or_default();
        stamps.observe(&s, ClockTime::new(14, 18).unwrap_or_default(), &saved, now);
        let built = snapshot(&s, &stamps, now, None);
        let turn = &built.transcript.turns()[0];
        assert_eq!(turn.ask.at, ClockTime::new(9, 0).unwrap_or_default());
        let reply = turn.reply.as_ref().expect("a reply");
        assert_eq!(reply.at, ClockTime::new(9, 1).unwrap_or_default());
        assert!(matches!(reply.state, ReplyState::Done(Outcome::Answered { worked, .. }) if worked == Duration::from_secs(2)));
        assert_eq!(built.transcript.head().started, Some(ClockTime::new(9, 0).unwrap_or_default()));
    }

    #[test]
    fn how_long_a_turn_took_is_what_the_adapter_saw() {
        let mut stamps = Stamps::default();
        let t0 = Instant::now();
        let mut s = state(vec![user(1, "go")]);
        s.busy = true;
        stamps.observe(&s, ClockTime::default(), &|_| ClockTime::default(), t0);
        assert_eq!(stamps.elapsed(t0 + Duration::from_secs(5)), Duration::from_secs(5));
        s.busy = false;
        s.messages.push(assistant(2, "ok", ChatTurnStatus::Answered));
        stamps.observe(&s, ClockTime::default(), &|_| ClockTime::default(), t0 + Duration::from_secs(42));
        let built = snapshot(&s, &stamps, t0 + Duration::from_secs(43), None);
        let reply = built.transcript.turns()[0].reply.as_ref().expect("a reply");
        assert!(matches!(reply.state, ReplyState::Done(Outcome::Answered { worked, .. }) if worked == Duration::from_secs(42)));
    }

    #[test]
    fn a_saved_session_is_known_by_its_file() {
        let mut s = state(vec![user(1, "a")]);
        s.session_path = Some("/s/a.json".into());
        assert_eq!(build(&s).transcript.head().id, sessions::id_of_path("/s/a.json"));
        s.session_path = None;
        s.chat_id = 3;
        assert_eq!(build(&s).transcript.head().id, sessions::id_of_chat(3));
    }

    #[test]
    fn a_question_waiting_is_carried_through() {
        let mut s = state(Vec::new());
        s.pending_elicitation = Some(jev_chat_core::ipc::ChatElicitationPrompt {
            request_id: "elicit_1".into(),
            server: "linear".into(),
            message: "Which team?".into(),
            fields: Vec::new(),
            url: None,
            unsupported: None,
        });
        assert_eq!(build(&s).question.map(|q| q.server), Some("linear".into()));
    }
}
