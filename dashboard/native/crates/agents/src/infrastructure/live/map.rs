//! The anti-corruption layer: facts read from jev-code's files and the desktop chat
//! service's state, turned into the monitor's agents. Pure: time arrives as milliseconds.

use std::collections::HashMap;

use jev_chat_core::ipc::{
    ChatBackgroundSession, ChatMessage, ChatMode, ChatPermissionPrompt, ChatPin, ChatRole,
    ChatSessionState, ChatToolCall, ChatTurnStatus,
};
use jev_usage_core::provider::ProviderKey;
use jev_usage_core::text::provider_name;

use super::wire::{StepFact, TurnFact, WorkerFact};
use crate::domain::agent::{
    Agent, AgentId, AgentState, Approval, Ask, Block, Detail, Origin, Question, Span, Step,
    StepResult, Verb,
};

/// What the person reads where the files say nothing better.
mod copy {
    /// A terminal turn's provider: jev-code routes it, the marker does not say to whom.
    pub const TERMINAL_PROVIDER: &str = "jev-code";
    /// …and its model.
    pub const AUTO_MODEL: &str = "Auto";
    /// A desktop chat routed automatically.
    pub const AUTO_PROVIDER: &str = "Auto";
    /// A terminal turn with no prompt on its marker.
    pub const TERMINAL_TITLE: &str = "Terminal session";
    /// What a terminal turn is doing: the marker only says it runs.
    pub const TERMINAL_SUMMARY: &str = "Running a turn in a terminal.";
    /// A chat with nothing said yet.
    pub const NEW_SESSION: &str = "New session";
    /// A worker that has made no tool call yet.
    pub const WORKER_STARTING: &str = "Starting.";
    /// A worker whose server is gone while it ran.
    pub const SERVER_GONE: &str = "its server stopped";
    /// A desktop chat working with nothing streamed yet.
    pub const WORKING: &str = "Working on it.";
    /// A chat whose last turn answered.
    pub const DONE: &str = "done";
    /// A chat whose last turn failed.
    pub const FAILED: &str = "failed";
    /// A chat no model could take.
    pub const NO_ROUTE: &str = "no model could take it";
    /// A chat the person stopped.
    pub const CANCELLED: &str = "stopped by you";
    /// The rail's short form of an approval in a chat behind the front one.
    pub const BEHIND_SHORT: &str = "an approval";
    /// What the monitor can say about that approval: the service shows only the front chat.
    pub const BEHIND_EXPLANATION: &str = "This chat runs behind the open one. Allow or Deny brings it to the front first.";
    /// The policy part when the command reaches outside the workspace.
    pub const OUTSIDE: &str = "outside the workspace";
}

/// An agent with the moments its clocks count from, so elapsed time is measured when it is
/// read rather than when the files were.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Timed {
    /// The agent, its clocks at zero.
    pub agent: Agent,
    /// When its turn started (ms since the epoch).
    pub started_ms: u64,
    /// When it started waiting on the person, while it does.
    pub waiting_ms: Option<u64>,
    /// When it stopped, once it has (the turn's clock stops there).
    pub ended_ms: Option<u64>,
}

impl Timed {
    /// The agent with its clocks read at `now_ms`.
    pub fn at(&self, now_ms: u64) -> Agent {
        let secs = |from: u64, to: u64| to.saturating_sub(from) / 1000;
        Agent {
            elapsed_secs: secs(self.started_ms, self.ended_ms.unwrap_or(now_ms)),
            waiting_secs: self.waiting_ms.map_or(0, |since| secs(since, now_ms)),
            ..self.agent.clone()
        }
    }
}

fn base(id: AgentId, origin: Origin) -> Agent {
    Agent {
        id,
        title: String::new(),
        provider: String::new(),
        model: String::new(),
        repo: String::new(),
        origin,
        here: false,
        state: AgentState::Working,
        elapsed_secs: 0,
        waiting_secs: 0,
        step_count: 0,
        recent: Vec::new(),
        summary: String::new(),
        turn: Vec::new(),
    }
}

/// The last part of a folder path ("jev-router" for `/home/me/src/jev-router/`).
pub fn folder_name(path: &str) -> String {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
}

/// `text` cut to `max` characters, with `…` when it was longer.
pub fn cut(text: &str, max: usize) -> String {
    let text = text.trim();
    match text.char_indices().nth(max) {
        None => text.to_owned(),
        Some((at, _)) => format!("{}…", text.get(..at).unwrap_or(text).trim_end()),
    }
}

/// A provider id as people name it ("codex" → "Codex"); an unknown id as written.
pub fn provider_label(id: &str) -> String {
    let id = id.trim().to_ascii_lowercase();
    let key = match id.as_str() {
        "gemini" | "agy" | "google" => Some(ProviderKey::Antigravity),
        "openai" | "chatgpt" => Some(ProviderKey::Codex),
        "anthropic" => Some(ProviderKey::Claude),
        "xai" => Some(ProviderKey::Grok),
        other => ProviderKey::ALL.into_iter().find(|key| key.as_str() == other),
    };
    key.map_or(id, |key| provider_name(key).to_owned())
}

/// A model id as the design writes it: Claude's family and version ("claude-sonnet-4-5" →
/// "Sonnet 4.5"); other ids as they are ("gpt-5.5").
pub fn model_label(id: &str) -> String {
    let Some(rest) = id.strip_prefix("claude-") else {
        return id.to_owned();
    };
    let mut words = rest.split('-');
    let Some(family) = words.next().filter(|f| f.chars().all(|c| c.is_ascii_alphabetic())) else {
        return id.to_owned();
    };
    // A dated id ends in an eight-digit day ("…-20250929"), which is not part of the version.
    let version: Vec<&str> = words.take_while(|w| w.len() < 8 && w.chars().all(|c| c.is_ascii_digit())).collect();
    let mut family = family.to_owned();
    if let Some(first) = family.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    if version.is_empty() {
        family
    } else {
        format!("{family} {}", version.join("."))
    }
}

/// A tool call's one-line summary ("Bash cargo test", "Edit src/lib.rs") as a step row.
pub fn tool_step(summary: &str, result: StepResult) -> Step {
    let summary = summary.trim();
    let (head, rest) = summary.split_once(' ').unwrap_or((summary, ""));
    let rest = rest.trim();
    let (verb, kind) = match head {
        "Bash" | "Shell" | "shell" | "exec" | "run_shell_command" => (Verb::Run, Detail::Code),
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "apply_patch" | "write_file" | "replace" => (Verb::Edit, Detail::Link),
        "Read" | "Grep" | "Glob" | "LS" | "WebFetch" | "WebSearch" | "read_file" | "list_directory" | "search" => (Verb::Read, Detail::Code),
        _ => (Verb::Run, Detail::Code),
    };
    let detail = if rest.is_empty() || (verb == Verb::Run && !matches!(head, "Bash" | "Shell" | "shell" | "exec" | "run_shell_command")) {
        summary.to_owned()
    } else {
        rest.to_owned()
    };
    Step { verb, detail, kind, lines: None, result }
}

/// Prose with its `backticked` parts set as literal.
pub fn prose(text: &str) -> Vec<Span> {
    text.split('`')
        .enumerate()
        .filter(|(_, piece)| !piece.is_empty())
        .map(|(at, piece)| if at % 2 == 1 { Span::code(piece) } else { Span::text(piece) })
        .collect()
}

/// The last paragraph of `text` that has words in it.
fn last_paragraph(text: &str) -> &str {
    text.rsplit("\n\n").map(str::trim).find(|p| !p.is_empty()).unwrap_or("")
}

/// The first paragraph of `text` that has words in it, on one line and without the
/// backticks that mark code (a summary is plain text).
fn first_paragraph(text: &str) -> String {
    let para = text.split("\n\n").map(str::trim).find(|p| !p.is_empty()).unwrap_or("");
    para.split_whitespace().collect::<Vec<_>>().join(" ").replace('`', "")
}

/// The part of `command` that deletes or overwrites something, for the alert colour.
pub fn destructive_part(command: &str) -> Option<String> {
    const RISKY: [&str; 9] = ["rm ", "rmdir ", "mv ", "dd ", "shred ", "truncate ", "git reset --hard", "git clean -", "git push --force"];
    command
        .split("&&")
        .flat_map(|part| part.split(';'))
        .flat_map(|part| part.split("||"))
        .map(str::trim)
        .find(|part| RISKY.iter().any(|risky| part.starts_with(risky)) || part.starts_with("git push -f"))
        .map(str::to_owned)
}

// ── Terminal ────────────────────────────────────────────────────────────────────────────

/// A turn running in a terminal: watch only, with what its marker says.
pub fn turn_agent(id: AgentId, turn: &TurnFact) -> Timed {
    let title = if turn.prompt.trim().is_empty() { copy::TERMINAL_TITLE.to_owned() } else { turn.prompt.trim().to_owned() };
    Timed {
        agent: Agent {
            title,
            provider: copy::TERMINAL_PROVIDER.to_owned(),
            model: copy::AUTO_MODEL.to_owned(),
            repo: folder_name(&turn.project),
            summary: copy::TERMINAL_SUMMARY.to_owned(),
            ..base(id, Origin::Terminal)
        },
        started_ms: turn.started_ms,
        waiting_ms: None,
        ended_ms: None,
    }
}

/// The step rows of a worker's log: each tool call with the result that followed it. The
/// last call has no result yet while `working`.
fn worker_steps(steps: &[StepFact], working: bool) -> Vec<Step> {
    let mut rows: Vec<Step> = Vec::new();
    let mut open = false;
    for step in steps {
        match step {
            StepFact::Tool(summary) => {
                if open {
                    if let Some(last) = rows.last_mut() {
                        last.result = StepResult::Done;
                    }
                }
                rows.push(tool_step(summary, StepResult::Running));
                open = true;
            }
            StepFact::Result { ok } => {
                if let (true, Some(last)) = (open, rows.last_mut()) {
                    last.result = if *ok { StepResult::Done } else { StepResult::Failed };
                }
                open = false;
            }
            StepFact::Said(_) | StepFact::Thought => {}
        }
    }
    if open && !working {
        if let Some(last) = rows.last_mut() {
            last.result = StepResult::Done;
        }
    }
    rows
}

/// The latest turn of a worker's log: runs of steps and what it said, in order.
fn worker_turn(steps: &[StepFact], rows: &[Step]) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut rows = rows.iter();
    for step in steps {
        match step {
            StepFact::Tool(_) => {
                let Some(row) = rows.next() else { continue };
                match blocks.last_mut() {
                    Some(Block::Steps(run)) => run.push(row.clone()),
                    _ => blocks.push(Block::Steps(vec![row.clone()])),
                }
            }
            StepFact::Said(text) if !text.trim().is_empty() => blocks.push(Block::Prose(prose(text.trim()))),
            _ => {}
        }
    }
    blocks
}

/// The most recent actions a card shows.
const RECENT: usize = 3;

/// A worker on record, while it runs (`None` once it is done): `alive` says whether its
/// server still runs, `activity` is its tool count and latest call, `steps` its log so far.
pub fn worker_agent(id: AgentId, worker: &WorkerFact, alive: bool, activity: Option<&(u32, String)>, steps: &[StepFact]) -> Option<Timed> {
    if !worker.running {
        return None;
    }
    let rows = worker_steps(steps, alive);
    let said = steps.iter().rev().find_map(|s| match s {
        StepFact::Said(text) if !text.trim().is_empty() => Some(text.as_str()),
        _ => None,
    });
    let summary = match (said, activity) {
        (Some(text), _) => cut(&first_paragraph(text), 160),
        (None, Some((_, latest))) if !latest.is_empty() => latest.clone(),
        _ => copy::WORKER_STARTING.to_owned(),
    };
    let tools = u32::try_from(rows.len()).unwrap_or(u32::MAX);
    let title = if worker.title.trim().is_empty() { format!("Worker {}", worker.id) } else { worker.title.trim().to_owned() };
    Some(Timed {
        agent: Agent {
            title,
            provider: provider_label(&worker.provider),
            model: model_label(&worker.model),
            repo: folder_name(&worker.repo),
            state: if alive { AgentState::Working } else { AgentState::Stopped { reason: copy::SERVER_GONE.to_owned() } },
            step_count: activity.map_or(tools, |(count, _)| (*count).max(tools)),
            recent: rows.iter().skip(rows.len().saturating_sub(RECENT)).map(|row| Step { kind: Detail::Code, ..row.clone() }).collect(),
            turn: worker_turn(steps, &rows),
            summary,
            ..base(id, Origin::Terminal)
        },
        started_ms: worker.created_ms,
        waiting_ms: None,
        ended_ms: None,
    })
}

// ── Desktop ─────────────────────────────────────────────────────────────────────────────

/// When each desktop chat's clocks started, kept between snapshots of the chat service
/// (its state has no times of its own).
#[derive(Debug, Default)]
pub struct ChatClocks {
    chats: HashMap<u32, ChatClock>,
}

#[derive(Clone, Copy, Debug, Default)]
struct ChatClock {
    busy_since: Option<u64>,
    idle_since: Option<u64>,
    waiting_since: Option<u64>,
}

impl ChatClocks {
    fn tick(&mut self, chat: u32, busy: bool, waiting: bool, now_ms: u64) -> ChatClock {
        let clock = self.chats.entry(chat).or_default();
        if busy {
            // A turn after an idle spell starts its own clock.
            if clock.busy_since.is_none() || clock.idle_since.take().is_some() {
                clock.busy_since = Some(now_ms);
            }
        } else {
            clock.busy_since.get_or_insert(now_ms);
            clock.idle_since.get_or_insert(now_ms);
        }
        if waiting {
            clock.waiting_since.get_or_insert(now_ms);
        } else {
            clock.waiting_since = None;
        }
        *clock
    }

    /// Forgets chats that are no longer open.
    fn keep(&mut self, open: &[u32]) {
        self.chats.retain(|chat, _| open.contains(chat));
    }
}

fn mode_word(mode: ChatMode) -> &'static str {
    match mode {
        ChatMode::Ask => "Ask mode",
        ChatMode::Edit => "Edit mode",
        ChatMode::Plan => "Plan mode",
        ChatMode::Auto => "Auto mode",
    }
}

/// The approval card for a permission prompt.
pub fn approval(prompt: &ChatPermissionPrompt, mode: ChatMode) -> Approval {
    let command = prompt.summary.trim().to_owned();
    let (explanation, policy) = match &prompt.blocked_path {
        Some(path) => (
            format!("{} reaches {path}, outside the workspace, so it asked.", prompt.tool),
            format!("{} · {}", mode_word(mode), copy::OUTSIDE),
        ),
        None => (format!("{} needs your approval in {}.", prompt.tool, mode_word(mode)), mode_word(mode).to_owned()),
    };
    Approval {
        short: cut(&command, 24),
        destructive: destructive_part(&command),
        command,
        explanation,
        policy,
        can_always: prompt.can_always,
    }
}

/// The provider and model the chat shows: the route of the running turn, else the last
/// one that answered, else what it is pinned to.
fn chat_route(st: &ChatSessionState) -> (String, String) {
    if let Some(route) = &st.active_route {
        return (provider_name(route.provider).to_owned(), model_label(&route.model));
    }
    let last = st.messages.iter().rev().find(|m| m.role == ChatRole::Assistant && m.provider.is_some());
    if let Some(ChatMessage { provider: Some(provider), model, .. }) = last {
        return (provider_name(*provider).to_owned(), model.as_deref().map(model_label).unwrap_or_default());
    }
    pin_route(&st.pin)
}

fn pin_route(pin: &ChatPin) -> (String, String) {
    match pin {
        ChatPin::Auto => (copy::AUTO_PROVIDER.to_owned(), String::new()),
        ChatPin::Provider { provider } => (provider_name(*provider).to_owned(), copy::AUTO_MODEL.to_owned()),
        ChatPin::Model { provider, model } => (provider_name(*provider).to_owned(), model_label(model)),
    }
}

fn chat_title(st: &ChatSessionState) -> String {
    st.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| {
        st.messages
            .iter()
            .find(|m| m.role == ChatRole::User)
            .map_or_else(|| copy::NEW_SESSION.to_owned(), |m| cut(m.content.lines().find(|l| !l.trim().is_empty()).unwrap_or(""), 80))
    })
}

fn chat_tool_step(tool: &ChatToolCall, running: bool) -> Step {
    let result = match tool.ok {
        Some(true) => StepResult::Done,
        Some(false) => StepResult::Failed,
        None if running => StepResult::Running,
        None => StepResult::Done,
    };
    let mut step = tool_step(&tool.summary, result);
    if let Some(edit) = &tool.edit {
        step.verb = Verb::Edit;
        step.kind = Detail::Link;
        step.detail.clone_from(&edit.path);
        step.lines = Some((u32::try_from(edit.added.len()).unwrap_or(u32::MAX), u32::try_from(edit.removed.len()).unwrap_or(u32::MAX)));
    }
    step
}

/// The turn as blocks: its tool calls as step rows, then what it said.
fn chat_turn(tools: &[ChatToolCall], text: &str, running: bool) -> (Vec<Step>, Vec<Block>) {
    let last = tools.len().saturating_sub(1);
    let rows: Vec<Step> = tools.iter().enumerate().map(|(at, tool)| chat_tool_step(tool, running && at == last)).collect();
    let mut blocks = Vec::new();
    if !rows.is_empty() {
        blocks.push(Block::Steps(rows.clone()));
    }
    for para in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        blocks.push(Block::Prose(prose(para)));
    }
    (rows, blocks)
}

/// The front chat (the one open in Chat), when anything has happened in it.
fn front_chat(id: AgentId, st: &ChatSessionState, clocks: &mut ChatClocks, now_ms: u64) -> Option<Timed> {
    if st.messages.is_empty() && !st.busy {
        return None;
    }
    let reply = st.messages.iter().rev().find(|m| m.role == ChatRole::Assistant);
    let (tools, text): (&[ChatToolCall], &str) = if st.busy {
        (&st.streaming_tools, &st.streaming_text)
    } else {
        reply.map_or((&[][..], ""), |m| (&m.tool_calls[..], m.content.as_str()))
    };
    let (rows, turn) = chat_turn(tools, text, st.busy);
    let state = if let Some(prompt) = &st.pending_permission {
        AgentState::WaitingForYou(Ask::Approval(approval(prompt, st.mode)))
    } else if st.busy {
        AgentState::Working
    } else {
        settled_state(reply)
    };
    let summary = match &state {
        AgentState::WaitingForYou(Ask::Approval(approval)) => approval.explanation.clone(),
        AgentState::Working => {
            let line = text.lines().rev().find(|l| !l.trim().is_empty()).or_else(|| st.notes.last().map(String::as_str));
            line.map_or_else(|| copy::WORKING.to_owned(), |l| cut(&l.replace('`', ""), 160))
        }
        _ => cut(&first_paragraph(text), 160),
    };
    let clock = clocks.tick(st.chat_id, st.busy, state.is_waiting(), now_ms);
    let (provider, model) = chat_route(st);
    Some(Timed {
        agent: Agent {
            title: chat_title(st),
            provider,
            model,
            repo: folder_name(&st.workspace),
            here: true,
            step_count: u32::try_from(rows.len()).unwrap_or(u32::MAX),
            recent: rows.iter().skip(rows.len().saturating_sub(RECENT)).map(|row| Step { kind: Detail::Code, ..row.clone() }).collect(),
            summary,
            turn,
            state,
            ..base(id, Origin::Desktop)
        },
        started_ms: clock.busy_since.unwrap_or(now_ms),
        waiting_ms: clock.waiting_since,
        ended_ms: clock.idle_since,
    })
}

/// How a chat that is not running stands, from its last reply: a reply that ends in a
/// question waits for the person; a failed or stopped one is stopped.
fn settled_state(reply: Option<&ChatMessage>) -> AgentState {
    let Some(reply) = reply else {
        return AgentState::Stopped { reason: copy::DONE.to_owned() };
    };
    let reason = match reply.status {
        ChatTurnStatus::Answered => {
            let last = last_paragraph(&reply.content);
            if last.ends_with('?') {
                let sentence = last.rsplit(['.', '!', '\n']).map(str::trim).find(|s| !s.is_empty()).unwrap_or(last);
                let changed = reply.changed_files.len();
                return AgentState::WaitingForYou(Ask::Question(Question {
                    text: last.to_owned(),
                    choices: Vec::new(),
                    short: cut(sentence, 32),
                    note: match changed {
                        0 => String::new(),
                        1 => "1 file changed".to_owned(),
                        n => format!("{n} files changed"),
                    },
                }));
            }
            copy::DONE
        }
        ChatTurnStatus::Failed => copy::FAILED,
        ChatTurnStatus::NoRoute => copy::NO_ROUTE,
        ChatTurnStatus::Cancelled => copy::CANCELLED,
    };
    AgentState::Stopped { reason: reason.to_owned() }
}

/// A chat left behind the front one: the service says only whether it runs and waits.
fn behind_chat(id: AgentId, chat: &ChatBackgroundSession, mode: ChatMode, pin: &ChatPin, clocks: &mut ChatClocks, now_ms: u64) -> Timed {
    let state = if chat.waiting {
        AgentState::WaitingForYou(Ask::Approval(Approval {
            command: String::new(),
            short: copy::BEHIND_SHORT.to_owned(),
            destructive: None,
            explanation: copy::BEHIND_EXPLANATION.to_owned(),
            policy: mode_word(mode).to_owned(),
            can_always: false,
        }))
    } else if chat.busy {
        AgentState::Working
    } else {
        AgentState::Stopped { reason: copy::DONE.to_owned() }
    };
    let clock = clocks.tick(chat.chat_id, chat.busy, chat.waiting, now_ms);
    let (provider, model) = pin_route(pin);
    Timed {
        agent: Agent {
            title: chat.title.clone(),
            provider,
            model,
            repo: folder_name(&chat.workspace),
            summary: match &state {
                AgentState::WaitingForYou(_) => copy::BEHIND_EXPLANATION.to_owned(),
                AgentState::Working => copy::WORKING.to_owned(),
                AgentState::Stopped { .. } => String::new(),
            },
            state,
            ..base(id, Origin::Desktop)
        },
        started_ms: clock.busy_since.unwrap_or(now_ms),
        waiting_ms: clock.waiting_since,
        ended_ms: clock.idle_since,
    }
}

/// Every desktop chat in the service's state: the front one (open here) and those behind
/// it. `id_of` names each chat's agent.
pub fn chat_agents(st: &ChatSessionState, id_of: &mut dyn FnMut(u32) -> AgentId, clocks: &mut ChatClocks, now_ms: u64) -> Vec<Timed> {
    let mut open: Vec<u32> = st.background.iter().map(|c| c.chat_id).collect();
    open.push(st.chat_id);
    clocks.keep(&open);
    let mut out: Vec<Timed> = st.background.iter().map(|chat| behind_chat(id_of(chat.chat_id), chat, st.mode, &st.pin, clocks, now_ms)).collect();
    out.extend(front_chat(id_of(st.chat_id), st, clocks, now_ms));
    out
}

/// The last thing the person asked in the front chat (what "Retry on Auto" sends again).
pub fn last_prompt(st: &ChatSessionState) -> Option<String> {
    st.messages.iter().rev().find(|m| m.role == ChatRole::User).map(|m| m.content.clone()).filter(|p| !p.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_read_as_the_design_writes_them() {
        assert_eq!(provider_label("codex"), "Codex");
        assert_eq!(provider_label("gemini"), "Antigravity");
        assert_eq!(provider_label("mystery"), "mystery");
        assert_eq!(model_label("claude-sonnet-4-5"), "Sonnet 4.5");
        assert_eq!(model_label("claude-opus-4-1-20250805"), "Opus 4.1");
        assert_eq!(model_label("claude-haiku"), "Haiku");
        assert_eq!(model_label("gpt-5.5"), "gpt-5.5");
        assert_eq!(folder_name("/home/me/src/jev-router/"), "jev-router");
        assert_eq!(cut("abcdef", 3), "abc…");
        assert_eq!(cut("abc", 3), "abc");
    }

    #[test]
    fn tool_summaries_become_step_rows() {
        let run = tool_step("Bash cargo test -p x", StepResult::Done);
        assert_eq!((run.verb, run.detail.as_str(), run.kind), (Verb::Run, "cargo test -p x", Detail::Code));
        let edit = tool_step("Edit src/lib.rs", StepResult::Done);
        assert_eq!((edit.verb, edit.detail.as_str(), edit.kind), (Verb::Edit, "src/lib.rs", Detail::Link));
        let read = tool_step("Read NEXT.md", StepResult::Done);
        assert_eq!(read.verb, Verb::Read);
        let other = tool_step("mcp__jev__delegate brief", StepResult::Done);
        assert_eq!((other.verb, other.detail.as_str()), (Verb::Run, "mcp__jev__delegate brief"));
    }

    #[test]
    fn prose_sets_backticked_parts_literal() {
        assert_eq!(prose("Run `cargo test` now"), vec![Span::text("Run "), Span::code("cargo test"), Span::text(" now")]);
    }

    #[test]
    fn the_destructive_part_of_a_command_is_found() {
        assert_eq!(destructive_part("rm -rf ~/x && cp a b").as_deref(), Some("rm -rf ~/x"));
        assert_eq!(destructive_part("ls; git reset --hard HEAD").as_deref(), Some("git reset --hard HEAD"));
        assert_eq!(destructive_part("cargo test"), None);
    }

    #[test]
    fn a_reply_that_asks_waits_and_one_that_failed_stopped() {
        let mut st = ChatSessionState::fresh("/w/jev-router".into(), Vec::new(), Default::default());
        let reply = |content: &str, status| ChatMessage {
            id: 1,
            role: ChatRole::Assistant,
            content: content.into(),
            provider: Some(ProviderKey::DeepSeek),
            model: Some("v4".into()),
            route_reason: None,
            tool_calls: Vec::new(),
            thinking: None,
            changed_files: vec!["a".into(), "b".into()],
            status,
            usage: None,
            attachments: Vec::new(),
        };
        st.messages.push(reply("All done.\n\nCommit and release as 1.41.0?", ChatTurnStatus::Answered));
        let mut clocks = ChatClocks::default();
        let agents = chat_agents(&st, &mut |chat| AgentId(chat + 1), &mut clocks, 5_000);
        let [agent] = agents.as_slice() else { panic!("one agent") };
        let AgentState::WaitingForYou(Ask::Question(question)) = &agent.agent.state else { panic!("{:?}", agent.agent.state) };
        assert_eq!(question.text, "Commit and release as 1.41.0?");
        assert_eq!(question.note, "2 files changed");
        assert_eq!((agent.agent.provider.as_str(), agent.agent.model.as_str()), ("DeepSeek", "v4"));
        st.messages.push(reply("It broke.", ChatTurnStatus::Failed));
        let agents = chat_agents(&st, &mut |chat| AgentId(chat + 1), &mut clocks, 6_000);
        assert_eq!(agents.first().map(|a| a.agent.state.clone()), Some(AgentState::Stopped { reason: "failed".into() }));
    }
}
