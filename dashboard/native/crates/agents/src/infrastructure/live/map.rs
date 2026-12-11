//! The anti-corruption layer: facts read from jev-code's files and the desktop chat
//! service's state, turned into the monitor's agents. Pure: time arrives as milliseconds.

use std::collections::HashMap;

use jev_chat_core::ipc::{
    ChatBackgroundSession, ChatMessage, ChatMode, ChatPermissionPrompt, ChatPin, ChatRole,
    ChatSessionState, ChatToolCall, ChatTurnStatus,
};
use jev_usage_core::provider::ProviderKey;
use jev_usage_core::text::provider_name;

use super::wire::{AskFact, AskFactKind, StepFact, TurnFact, WorkerFact};
use crate::domain::wording::{self, Mode};
use crate::domain::agent::{
    Agent, AgentId, AgentState, Approval, Ask, Block, Detail, Origin, Question, Span, Step,
    StepResult, Verb,
};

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

/// The tools that run a shell command.
const SHELL_TOOLS: [&str; 5] = ["Bash", "Shell", "shell", "exec", "run_shell_command"];

/// What a tool named `name` does: changes files, reads them, or runs something (a shell
/// command, or a tool this does not know).
pub fn tool_verb(name: &str) -> Verb {
    match name {
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "apply_patch" | "write_file" | "replace" => Verb::Edit,
        "Read" | "Grep" | "Glob" | "LS" | "WebFetch" | "WebSearch" | "read_file" | "list_directory" | "search" => Verb::Read,
        _ => Verb::Run,
    }
}

/// A tool call's one-line summary ("Bash cargo test", "Edit src/lib.rs") as a step row.
pub fn tool_step(summary: &str, result: StepResult) -> Step {
    let summary = summary.trim();
    let (head, rest) = summary.split_once(' ').unwrap_or((summary, ""));
    let rest = rest.trim();
    let verb = tool_verb(head);
    let kind = if verb == Verb::Edit { Detail::Link } else { Detail::Code };
    let detail = if rest.is_empty() || (verb == Verb::Run && !SHELL_TOOLS.contains(&head)) {
        summary.to_owned()
    } else {
        rest.to_owned()
    };
    Step { verb, detail, kind, lines: None, result }
}

/// One line of Markdown as plain words: no heading marks, list bullets, emphasis or link
/// targets. Backticks stay, for [`prose`] to set as literal.
fn unmark_line(line: &str) -> String {
    let line = line.trim();
    let line = line.trim_start_matches('#').trim_start();
    let line = line.strip_prefix("> ").unwrap_or(line);
    let line = ["- ", "* ", "+ "].iter().find_map(|bullet| line.strip_prefix(bullet)).unwrap_or(line);
    let numbered = line.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    let line = numbered.map_or(line, |(_, rest)| rest);
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '`' => {
                in_code = !in_code;
                out.push(c);
            }
            '*' | '_' if !in_code => {
                // Emphasis marks go; a lone underscore inside a word (snake_case) stays.
                let inside_word = c == '_' && out.chars().last().is_some_and(char::is_alphanumeric) && chars.peek().is_some_and(|n| n.is_alphanumeric());
                if inside_word {
                    out.push(c);
                }
            }
            '[' if !in_code => {
                let rest: String = chars.clone().collect();
                match rest.split_once("](").and_then(|(label, tail)| tail.split_once(')').map(|(_, after)| (label, after.chars().count()))) {
                    Some((label, after)) if !label.contains(']') => {
                        out.push_str(label);
                        let skip = rest.chars().count() - after;
                        for _ in 0..skip {
                            chars.next();
                        }
                    }
                    _ => out.push(c),
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Markdown as plain words, a line at a time (see [`unmark_line`]); lines that held only a
/// rule or a fence go.
pub fn unmark(text: &str) -> String {
    text.lines()
        .filter(|line| {
            let t = line.trim();
            !(t.starts_with("```") || (t.len() >= 3 && t.chars().all(|c| matches!(c, '-' | '*' | '_'))))
        })
        .map(unmark_line)
        .collect::<Vec<_>>()
        .join("\n")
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
    let para = text.split("\n\n").map(str::trim).find(|p| !p.trim_matches(['#', ' ']).is_empty()).unwrap_or("");
    unmark(para).split_whitespace().collect::<Vec<_>>().join(" ").replace('`', "")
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

/// A turn running in a terminal, with what its marker says: working, or waiting on the
/// question it posted (`ask`), which the monitor can answer.
pub fn turn_agent(id: AgentId, turn: &TurnFact, ask: Option<&AskFact>) -> Timed {
    let title = if turn.prompt.trim().is_empty() { wording::TERMINAL_TITLE.to_owned() } else { turn.prompt.trim().to_owned() };
    let state = ask.map_or(AgentState::Working, |ask| AgentState::WaitingForYou(terminal_ask(&ask.kind)));
    Timed {
        agent: Agent {
            title,
            provider: wording::TERMINAL_PROVIDER.to_owned(),
            model: wording::AUTO_MODEL.to_owned(),
            repo: folder_name(&turn.project),
            summary: wording::TERMINAL_SUMMARY.to_owned(),
            state,
            ..base(id, Origin::Terminal)
        },
        started_ms: turn.started_ms,
        waiting_ms: ask.map(|ask| ask.asked_ms),
        ended_ms: None,
    }
}

/// jev-code's mode word, as the cards name it; an unknown one reads as Ask (it asked).
fn terminal_mode(word: &str) -> Mode {
    match word {
        "edit" => Mode::Edit,
        "plan" => Mode::Plan,
        "auto" => Mode::Auto,
        _ => Mode::Ask,
    }
}

/// The card for a terminal turn's posted question. Of several questions, the first is asked
/// here; the rest are skipped when it is answered.
fn terminal_ask(kind: &AskFactKind) -> Ask {
    match kind {
        AskFactKind::Approval { tool, summary, mode, blocked_path, always } => {
            let command = summary.trim().to_owned();
            let (explanation, policy) = wording::approval_words(tool, blocked_path.as_deref(), terminal_mode(mode));
            let verb = tool_verb(tool);
            let destructive = (verb == Verb::Run).then(|| destructive_part(&command)).flatten();
            Ask::Approval(Approval { short: cut(&command, 24), destructive, command, explanation, policy, can_always: always.is_some(), verb })
        }
        AskFactKind::Questions(questions) => {
            let (text, choices) = questions.first().cloned().unwrap_or_default();
            Ask::Question(Question { short: cut(&text, 32), text, choices, note: String::new() })
        }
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
            StepFact::Said(text) if !text.trim().is_empty() => blocks.push(Block::Prose(prose(unmark(text).trim()))),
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
        _ => wording::WORKER_STARTING.to_owned(),
    };
    let tools = u32::try_from(rows.len()).unwrap_or(u32::MAX);
    let title = if worker.title.trim().is_empty() { wording::worker_title(&worker.id) } else { worker.title.trim().to_owned() };
    Some(Timed {
        agent: Agent {
            title,
            provider: provider_label(&worker.provider),
            model: model_label(&worker.model),
            repo: folder_name(&worker.repo),
            state: if alive { AgentState::Working } else { AgentState::Stopped { reason: wording::SERVER_GONE.to_owned() } },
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

fn mode_of(mode: ChatMode) -> Mode {
    match mode {
        ChatMode::Ask => Mode::Ask,
        ChatMode::Edit => Mode::Edit,
        ChatMode::Plan => Mode::Plan,
        ChatMode::Auto => Mode::Auto,
    }
}

/// The approval card for a permission prompt.
pub fn approval(prompt: &ChatPermissionPrompt, mode: ChatMode) -> Approval {
    let command = prompt.summary.trim().to_owned();
    let (explanation, policy) = wording::approval_words(&prompt.tool, prompt.blocked_path.as_deref(), mode_of(mode));
    let verb = tool_verb(&prompt.tool);
    Approval {
        short: cut(&command, 24),
        destructive: (verb == Verb::Run).then(|| destructive_part(&command)).flatten(),
        command,
        explanation,
        policy,
        can_always: prompt.can_always,
        verb,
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
        ChatPin::Auto => (wording::AUTO_PROVIDER.to_owned(), String::new()),
        ChatPin::Provider { provider } => (provider_name(*provider).to_owned(), wording::AUTO_MODEL.to_owned()),
        ChatPin::Model { provider, model } => (provider_name(*provider).to_owned(), model_label(model)),
    }
}

fn chat_title(st: &ChatSessionState) -> String {
    st.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| {
        st.messages
            .iter()
            .find(|m| m.role == ChatRole::User)
            .map_or_else(|| wording::NEW_SESSION.to_owned(), |m| cut(m.content.lines().find(|l| !l.trim().is_empty()).unwrap_or(""), 80))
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
    for para in text.split("\n\n").map(unmark).filter(|p| !p.trim().is_empty()) {
        blocks.push(Block::Prose(prose(para.trim())));
    }
    (rows, blocks)
}

/// What a working chat says it is doing: the last line it streamed, else `fallback` (a
/// status note), else that it works.
fn latest_line(text: &str, fallback: Option<&str>) -> String {
    let line = text.lines().rev().find(|l| !l.trim().is_empty()).or(fallback);
    line.map_or_else(|| wording::WORKING.to_owned(), |l| cut(&unmark_line(l).replace('`', ""), 160))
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
        AgentState::Working => latest_line(text, st.notes.last().map(String::as_str)),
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
        return AgentState::Stopped { reason: wording::DONE.to_owned() };
    };
    let reason = match reply.status {
        ChatTurnStatus::Answered => {
            let last = unmark(last_paragraph(&reply.content)).replace('`', "");
            let last = last.trim();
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
            wording::DONE
        }
        ChatTurnStatus::Failed => wording::FAILED,
        ChatTurnStatus::NoRoute => wording::NO_ROUTE,
        ChatTurnStatus::Cancelled => wording::CANCELLED,
    };
    AgentState::Stopped { reason: reason.to_owned() }
}

/// A chat left behind the front one: its turn's steps and words, the approval it waits on
/// and who answers it, as the service sums it up.
fn behind_chat(id: AgentId, chat: &ChatBackgroundSession, mode: ChatMode, pin: &ChatPin, clocks: &mut ChatClocks, now_ms: u64) -> Timed {
    let (rows, turn) = chat_turn(&chat.tools, &chat.said, chat.busy);
    let state = if let Some(prompt) = &chat.pending_permission {
        AgentState::WaitingForYou(Ask::Approval(approval(prompt, mode)))
    } else if chat.waiting {
        AgentState::WaitingForYou(Ask::Approval(Approval {
            command: String::new(),
            short: wording::BEHIND_SHORT.to_owned(),
            destructive: None,
            explanation: wording::BEHIND_EXPLANATION.to_owned(),
            policy: mode_of(mode).word().to_owned(),
            can_always: false,
            verb: Verb::Run,
        }))
    } else if chat.busy {
        AgentState::Working
    } else {
        AgentState::Stopped { reason: wording::DONE.to_owned() }
    };
    let summary = match &state {
        AgentState::WaitingForYou(_) => wording::BEHIND_EXPLANATION.to_owned(),
        AgentState::Working => latest_line(&chat.said, None),
        AgentState::Stopped { .. } => cut(&first_paragraph(&chat.said), 160),
    };
    let clock = clocks.tick(chat.chat_id, chat.busy, state.is_waiting(), now_ms);
    let (provider, model) = chat.route.as_ref().map_or_else(|| pin_route(pin), |route| (provider_name(route.provider).to_owned(), model_label(&route.model)));
    Timed {
        agent: Agent {
            title: chat.title.clone(),
            provider,
            model,
            repo: folder_name(&chat.workspace),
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
    fn a_chat_behind_shows_its_steps_route_and_approval() {
        let mut st = ChatSessionState::fresh("/w/jev-router".into(), Vec::new(), Default::default());
        let tool = |summary: &str, ok| ChatToolCall { summary: summary.into(), ok, output_preview: None, edit: None };
        st.background.push(ChatBackgroundSession {
            chat_id: 7,
            title: "Add a todo filter".into(),
            session_path: None,
            workspace: "/w/todo-api".into(),
            busy: true,
            waiting: true,
            tools: vec![tool("Read src/todos.js", Some(true)), tool("Grep listTodos", Some(true))],
            said: "Looking at **listTodos** first.".into(),
            route: Some(jev_chat_core::ipc::ChatRouteInfo {
                provider: ProviderKey::Claude,
                model: "claude-sonnet-4-5".into(),
                task: String::new(),
                reason: String::new(),
                switched_provider: false,
            }),
            pending_permission: Some(ChatPermissionPrompt {
                request_id: "r".into(),
                tool: "Edit".into(),
                summary: "src/todos.js".into(),
                blocked_path: None,
                can_always: true,
                always_label: None,
                edit: None,
            }),
        });
        let mut clocks = ChatClocks::default();
        let agents = chat_agents(&st, &mut |chat| AgentId(chat), &mut clocks, 1_000);
        let [behind] = agents.as_slice() else { panic!("{agents:?}") };
        let agent = &behind.agent;
        assert_eq!((agent.provider.as_str(), agent.model.as_str(), agent.step_count), ("Claude", "Sonnet 4.5", 2));
        let AgentState::WaitingForYou(Ask::Approval(approval)) = &agent.state else { panic!("{:?}", agent.state) };
        assert_eq!((approval.verb, approval.command.as_str()), (Verb::Edit, "src/todos.js"));
        assert!(agent.turn.iter().any(|block| *block == Block::Prose(vec![Span::text("Looking at listTodos first.")])));
    }

    #[test]
    fn markdown_reads_as_plain_words() {
        assert_eq!(unmark("## Summary\n- **Fixed** the `parse_args` bug\n1. See [the guide](https://x.y/z) now"), "Summary\nFixed the `parse_args` bug\nSee the guide now");
        assert_eq!(unmark("```js\nlet a_b = 1;\n```\n---\nsnake_case stays, _this_ goes"), "let a_b = 1;\nsnake_case stays, this goes");
        assert_eq!(first_paragraph("## Done\n\nRest"), "Done");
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
            at_ms: None,
            took_ms: None,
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
