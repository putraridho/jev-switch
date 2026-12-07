//! Stateful coding-agent chat service for Flashboard's integrated Chat tab.

use crate::attachments::{self, MAX_PER_MESSAGE};
use crate::engine_bridge::{
    archived_history, build_engine, catalog_models, history_entry, history_page, mark_session,
    name_session, provider_statuses,
    resolve_permission, resume_session, run_turn, session_path, transcript, CancelToken, ChatSink,
    DesktopChatUi, EngineHandle, PermissionMap, TOOL_EDIT, TOOL_RESULT,
};
use crate::settings::{ChoicesStore, PendingSettings};
use jev_chat_core::ipc::{
    ChatAttachResult, ChatAttachment, ChatDirListing, ChatEvent, ChatHistoryEntry, ChatHistoryPage,
    ChatMessage, ChatMode, ChatPermissionReply, ChatPin, ChatQueuedMessage, ChatRole,
    ChatSessionMark, ChatSessionState, ChatToolCall, ChatTurnStatus,
};
use jev_usage_core::ipc::CommandError;
use jev_usage_core::port::SourceId;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::{broadcast, mpsc, Mutex as AsyncMutex, MutexGuard as AsyncMutexGuard};

/// The most sessions one history page carries.
pub const HISTORY_PAGE_MAX: usize = 200;
/// The most messages that can wait for the running turn.
pub const QUEUE_MAX: usize = 20;

/// The folder the chat opens in. A launch from Finder or the Dock starts in `/`, which is
/// never a project, so that (or no folder at all) falls back to the home folder. Inside a git
/// repository the chat opens at the repository root rather than the subfolder it was
/// started from (a dev run starts in `dashboard/src-tauri`).
pub fn default_workspace(cwd: Option<PathBuf>, home: Option<PathBuf>) -> PathBuf {
    let start = match cwd {
        Some(dir) if dir.parent().is_some() => dir,
        _ => return home.unwrap_or_else(|| PathBuf::from("/")),
    };
    start
        .ancestors()
        .take_while(|dir| Some(*dir) != home.as_deref())
        .find(|dir| dir.parent().is_some() && dir.join(".git").exists())
        .map_or_else(|| start.clone(), Path::to_path_buf)
}

/// Shared broadcast sink updating `ChatSessionState` and pushing live events.
struct SharedSink {
    state: Arc<Mutex<ChatSessionState>>,
    events: broadcast::Sender<ChatEvent>,
}

impl ChatSink for SharedSink {
    fn emit(&self, event: ChatEvent) {
        {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            match &event {
                ChatEvent::State { state } => *st = (**state).clone(),
                ChatEvent::TextDelta { text } => st.streaming_text.push_str(text),
                ChatEvent::ThinkingDelta { text } => st.streaming_thinking.push_str(text),
                ChatEvent::RouteChosen { route } => st.active_route = Some(route.clone()),
                ChatEvent::ToolActivity { tool } => merge_tool(&mut st.streaming_tools, tool),
                ChatEvent::Note { line } => st.notes.push(line.clone()),
                ChatEvent::PermissionRequested { prompt } => {
                    st.pending_permission = Some(prompt.clone());
                }
                ChatEvent::PermissionCleared { request_id } => {
                    if st
                        .pending_permission
                        .as_ref()
                        .is_some_and(|p| p.request_id == *request_id)
                    {
                        st.pending_permission = None;
                    }
                }
            }
        }
        let _ = self.events.send(event);
    }
}

/// Folds one tool event into the running list: a result or an edit diff belongs to the
/// tool row before it (an edit is not done until its result arrives, so it never sets `ok`).
fn merge_tool(tools: &mut Vec<ChatToolCall>, tool: &ChatToolCall) {
    match (tool.summary.as_str(), tools.last_mut()) {
        (TOOL_RESULT, Some(last)) => {
            last.ok = tool.ok;
            last.output_preview.clone_from(&tool.output_preview);
        }
        (TOOL_EDIT, Some(last)) => last.edit.clone_from(&tool.edit),
        (TOOL_EDIT, None) => tools.push(ChatToolCall {
            summary: tool
                .edit
                .as_ref()
                .map_or_else(|| String::from("Edit"), |e| format!("Edit {}", e.path)),
            ..tool.clone()
        }),
        _ => tools.push(tool.clone()),
    }
}

/// Handle held in Tauri state to drive the coding-agent chat tab.
#[derive(Clone)]
pub struct ChatServiceHandle {
    state: Arc<Mutex<ChatSessionState>>,
    engine: Arc<AsyncMutex<Option<EngineHandle>>>,
    /// Setting changes made while the engine was busy; it gets them when next free.
    /// Locked after `state` when both are held.
    pending: Arc<Mutex<PendingSettings>>,
    cancel: Arc<Mutex<Option<CancelToken>>>,
    pending_perms: PermissionMap,
    events: broadcast::Sender<ChatEvent>,
    sink: Arc<dyn ChatSink>,
    usage_signal: Option<mpsc::Sender<SourceId>>,
    next_msg_id: Arc<Mutex<u64>>,
    rt: tokio::runtime::Handle,
    /// Bumped by every new session or folder change, so a late title is not put on the
    /// wrong conversation.
    session_gen: Arc<AtomicU64>,
    /// Set once a title has been asked for in this session.
    title_asked: Arc<AtomicBool>,
    /// The `claude` binary the title is asked through.
    title_bin: Arc<str>,
    /// Where the mode, Orchestrate switch and pin are saved for the next session and start.
    choices: Arc<dyn ChoicesStore>,
    /// Held while the choices are saved, so saves happen one at a time.
    save_lock: Arc<Mutex<()>>,
}

impl ChatServiceHandle {
    /// Creates the service handle initialized at `workspace` with the mode, Orchestrate
    /// switch and pin saved in `choices` (lazy engine boot in background, which starts with
    /// them). Every later change to them is saved there.
    pub fn start(
        workspace: PathBuf,
        choices: Arc<dyn ChoicesStore>,
        usage_signal: Option<mpsc::Sender<SourceId>>,
        rt: tokio::runtime::Handle,
    ) -> Self {
        let models = catalog_models();
        let saved = choices.load().fitted(&models);
        let initial =
            ChatSessionState::fresh(workspace.to_string_lossy().into_owned(), models, saved);
        let state = Arc::new(Mutex::new(initial));
        let (events, _) = broadcast::channel::<ChatEvent>(256);
        let sink = Arc::new(SharedSink {
            state: Arc::clone(&state),
            events: events.clone(),
        });
        let engine = Arc::new(AsyncMutex::new(None));
        let handle = Self {
            state,
            engine,
            pending: Arc::new(Mutex::new(PendingSettings::default())),
            cancel: Arc::new(Mutex::new(None)),
            pending_perms: Arc::new(Mutex::new(HashMap::new())),
            events,
            sink,
            usage_signal,
            next_msg_id: Arc::new(Mutex::new(0)),
            rt: rt.clone(),
            session_gen: Arc::new(AtomicU64::new(0)),
            title_asked: Arc::new(AtomicBool::new(false)),
            title_bin: Arc::from(crate::title::claude_bin()),
            choices,
            save_lock: Arc::new(Mutex::new(())),
        };
        let init_handle = handle.clone();
        rt.spawn(async move {
            let _ = init_handle.ensure_engine().await;
        });
        handle
    }

    /// Uses `bin` instead of `claude` for session titles (tests).
    #[must_use]
    pub fn with_title_bin(mut self, bin: &str) -> Self {
        self.title_bin = Arc::from(bin);
        self
    }

    /// Forgets the session's title, and makes any title still being written arrive too late.
    fn reset_title(&self, st: &mut ChatSessionState) {
        st.title = None;
        self.session_gen.fetch_add(1, Ordering::SeqCst);
        self.title_asked.store(false, Ordering::SeqCst);
    }

    /// After the session's first answered reply, asks a small model for a title in the
    /// background. Once per session; the first-prompt title stays until it arrives.
    fn maybe_request_title(&self, st: &ChatSessionState) {
        if st.title.is_some() {
            return;
        }
        let Some(reply) = st
            .messages
            .iter()
            .rev()
            .find(|m| m.role == ChatRole::Assistant && m.status == ChatTurnStatus::Answered)
        else {
            return;
        };
        let Some(prompt) = st.messages.iter().find(|m| m.role == ChatRole::User) else {
            return;
        };
        if self.title_asked.swap(true, Ordering::SeqCst) {
            return;
        }
        let (prompt, reply) = (prompt.content.clone(), reply.content.clone());
        let generation = self.session_gen.load(Ordering::SeqCst);
        let service = self.clone();
        self.rt.spawn(async move {
            let cwd = std::env::temp_dir();
            let title =
                crate::title::generate_title(&service.title_bin, &cwd, &prompt, &reply).await;
            let Some(title) = title else { return };
            {
                let mut st = service.state.lock().unwrap_or_else(PoisonError::into_inner);
                if service.session_gen.load(Ordering::SeqCst) != generation || st.title.is_some() {
                    return;
                }
                st.title = Some(title.clone());
            }
            service.emit_full_state();
            // Saved as the session's name, so the history (here and in the terminal) shows it.
            let mut eng_guard = service.lock_engine().await;
            if service.session_gen.load(Ordering::SeqCst) == generation {
                if let Some(eng) = eng_guard.as_mut() {
                    name_session(eng, &title);
                    let path = session_path(eng);
                    drop(eng_guard);
                    let mut st = service.state.lock().unwrap_or_else(PoisonError::into_inner);
                    st.session_path = path;
                }
            }
        });
    }

    /// The folder Settings › Workspace applies to, and whether Orchestrate (whose built-in MCP
    /// server it lists) is on.
    pub fn workspace_scope(&self) -> (PathBuf, bool) {
        let st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        (PathBuf::from(&st.workspace), st.orchestrate)
    }

    /// Subscribes to live `ChatEvent` stream.
    pub fn subscribe(&self) -> broadcast::Receiver<ChatEvent> {
        self.events.subscribe()
    }

    /// Returns the latest session state snapshot immediately.
    pub fn state(&self) -> ChatSessionState {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn next_id(&self) -> u64 {
        let mut guard = self
            .next_msg_id
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *guard = guard.saturating_add(1);
        *guard
    }

    fn emit_full_state(&self) {
        let snapshot = self.state();
        let _ = self.events.send(ChatEvent::State {
            state: Box::new(snapshot),
        });
    }

    /// The engine, with every setting change it has not had yet applied: whoever takes the
    /// engine (a turn above all) runs it with the settings the UI shows.
    async fn lock_engine(&self) -> AsyncMutexGuard<'_, Option<EngineHandle>> {
        let mut eng_guard = self.engine.lock().await;
        self.apply_pending(&mut eng_guard);
        eng_guard
    }

    /// Hands the kept setting changes to the engine held in `eng_guard`, if one is built.
    fn apply_pending(&self, eng_guard: &mut Option<EngineHandle>) {
        let Some(eng) = eng_guard.as_mut() else {
            return;
        };
        let changes = {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            st.settings_pending = false;
            std::mem::take(&mut *self.pending.lock().unwrap_or_else(PoisonError::into_inner))
        };
        if !changes.is_empty() {
            changes.apply_to(eng);
            self.emit_full_state();
        }
    }

    /// The settings a new engine is built with, from `st`: the engine will have every change
    /// made so far, so none is kept for it.
    fn settings_for_build(&self, st: &mut ChatSessionState) -> (ChatMode, bool, ChatPin, bool) {
        st.settings_pending = false;
        *self.pending.lock().unwrap_or_else(PoisonError::into_inner) = PendingSettings::default();
        (st.mode, st.orchestrate, st.pin.clone(), st.routing_enabled)
    }

    async fn ensure_engine(&self) -> Result<(), CommandError> {
        let mut eng_guard = self.engine.lock().await;
        if eng_guard.is_some() {
            return Ok(());
        }
        let (dir, (mode, orchestrate, pin, routing_enabled)) = {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            (
                PathBuf::from(&st.workspace),
                self.settings_for_build(&mut st),
            )
        };
        let built = build_engine(dir, mode, orchestrate, &pin, routing_enabled).await;
        let providers = provider_statuses(&built.engine);
        *eng_guard = Some(built.engine);
        // Changes made while it booted.
        self.apply_pending(&mut eng_guard);
        {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            st.jev_key_present = built.jev_key_present;
            st.providers = providers;
        }
        self.emit_full_state();
        Ok(())
    }

    /// Checks files offered as attachments (dropped or picked by path).
    pub fn attach_paths(&self, paths: Vec<String>) -> Vec<ChatAttachResult> {
        paths
            .iter()
            .map(|p| attachments::check_path(Path::new(p.trim())))
            .collect()
    }

    /// Keeps uploaded or pasted bytes (`data`, base64) named `name` as an attachment.
    pub fn attach_data(&self, name: &str, data: &str) -> Result<ChatAttachResult, CommandError> {
        let dir = Self::staging_dir()?;
        Ok(attachments::stage_data(
            &dir,
            name,
            data,
            std::time::SystemTime::now(),
        ))
    }

    /// Keeps pasted `text` as an attachment.
    pub fn attach_text(&self, text: &str) -> Result<ChatAttachResult, CommandError> {
        if text.trim().is_empty() {
            return Err(CommandError::InvalidArgument);
        }
        let dir = Self::staging_dir()?;
        Ok(attachments::stage_text(
            &dir,
            text,
            std::time::SystemTime::now(),
        ))
    }

    fn staging_dir() -> Result<PathBuf, CommandError> {
        crate::engine_bridge::state_dir()
            .map(|state| attachments::staging_dir(&state))
            .ok_or(CommandError::Io)
    }

    /// Starts a coding-agent turn for `prompt` with the files at `attachment_paths`. Returns
    /// immediately once spawned; progress arrives over `chat_event`. Every attachment is
    /// checked again here, since a file can change between attaching and sending.
    pub async fn send_prompt(
        &self,
        prompt: String,
        attachment_paths: Vec<String>,
    ) -> Result<ChatSessionState, CommandError> {
        let trimmed = prompt.trim().to_owned();
        if attachment_paths.len() > MAX_PER_MESSAGE {
            return Err(CommandError::InvalidArgument);
        }
        let mut attached: Vec<ChatAttachment> = Vec::with_capacity(attachment_paths.len());
        for result in self.attach_paths(attachment_paths) {
            match result {
                ChatAttachResult::Ready { attachment } => attached.push(attachment),
                ChatAttachResult::Refused { .. } => return Err(CommandError::InvalidArgument),
            }
        }
        if trimmed.is_empty() && attached.is_empty() {
            return Err(CommandError::InvalidArgument);
        }
        {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if st.busy {
                // Sent while a turn runs: it runs after that turn, in order (as in jev-code).
                if st.queued.len() >= QUEUE_MAX {
                    return Err(CommandError::Busy);
                }
                let id = self.next_id();
                st.queued.push(ChatQueuedMessage {
                    id,
                    prompt: trimmed,
                    attachments: attached,
                });
                drop(st);
                self.emit_full_state();
                return Ok(self.state());
            }
            st.busy = true;
        }
        self.start_turn(trimmed, attached);
        Ok(self.state())
    }

    /// Removes a queued message before it runs (to edit it, or drop it).
    pub fn unqueue(&self, id: u64) -> Result<ChatSessionState, CommandError> {
        {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let before = st.queued.len();
            st.queued.retain(|m| m.id != id);
            if st.queued.len() == before {
                return Err(CommandError::InvalidArgument);
            }
        }
        self.emit_full_state();
        Ok(self.state())
    }

    /// Runs the next queued message, if any, once a turn has ended. True when one started.
    fn run_next_queued(&self) -> bool {
        let next = {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if st.busy || st.queued.is_empty() {
                return false;
            }
            st.busy = true;
            st.queued.remove(0)
        };
        // Checked again: a file can change while it waits in the queue.
        let rechecked: Vec<ChatAttachment> = next
            .attachments
            .iter()
            .filter_map(|a| match attachments::check_path(Path::new(&a.path)) {
                ChatAttachResult::Ready { attachment } => Some(attachment),
                ChatAttachResult::Refused { .. } => None,
            })
            .collect();
        let dropped = rechecked.len() != next.attachments.len();
        self.start_turn(next.prompt, rechecked);
        if dropped {
            self.sink.emit(ChatEvent::Note {
                line: String::from(
                    "A file queued with this message changed or went away, so it was left out.",
                ),
            });
        }
        true
    }

    /// Starts the turn for a message whose `busy` flag the caller has just set. Returns at
    /// once; progress arrives over `chat_event`.
    fn start_turn(&self, trimmed: String, attached: Vec<ChatAttachment>) {
        let (engine_prompt, images) = attachments::compose(&trimmed, &attached);
        {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            st.active_route = None;
            st.streaming_text.clear();
            st.streaming_thinking.clear();
            st.streaming_tools.clear();
            st.notes.clear();
            st.pending_permission = None;
            let user_id = self.next_id();
            st.messages.push(ChatMessage {
                id: user_id,
                role: ChatRole::User,
                content: trimmed.clone(),
                provider: None,
                model: None,
                route_reason: None,
                tool_calls: Vec::new(),
                thinking: None,
                changed_files: Vec::new(),
                status: ChatTurnStatus::Answered,
                usage: None,
                attachments: attached,
            });
        }
        self.emit_full_state();

        let cancel = CancelToken::new();
        {
            let mut c = self.cancel.lock().unwrap_or_else(PoisonError::into_inner);
            *c = Some(cancel.clone());
        }

        let service = self.clone();
        self.rt.spawn(async move {
            let _ = service.ensure_engine().await;
            let mut eng_guard = service.lock_engine().await;
            let Some(eng) = eng_guard.as_mut() else {
                let mut st = service.state.lock().unwrap_or_else(PoisonError::into_inner);
                st.busy = false;
                // No engine: the queued messages cannot run either.
                st.queued.clear();
                drop(st);
                service.emit_full_state();
                return;
            };
            let sink = Arc::clone(&service.sink);
            let mut ui = DesktopChatUi::new(
                sink,
                Arc::clone(&service.pending_perms),
                service.usage_signal.clone(),
            );
            eng.attach_images(images);
            let saved_before = session_path(eng);
            let summary = run_turn(eng, &engine_prompt, &mut ui, &cancel).await;
            let providers = provider_statuses(eng);
            let saved_to = session_path(eng);
            // Saved under a new key: someone else (the terminal) saved this session meanwhile.
            let forked = saved_before.is_some() && saved_to != saved_before;
            drop(eng_guard);

            {
                let mut c = service
                    .cancel
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                *c = None;
            }
            {
                let mut st = service.state.lock().unwrap_or_else(PoisonError::into_inner);
                let tool_calls = std::mem::take(&mut st.streaming_tools);
                let thinking_raw = std::mem::take(&mut st.streaming_thinking);
                let thinking = (!thinking_raw.trim().is_empty()).then_some(thinking_raw);
                let route_reason = st.active_route.as_ref().map(|r| r.reason.clone());
                let provider = summary
                    .provider
                    .or_else(|| st.active_route.as_ref().map(|r| r.provider));
                let model = summary
                    .model
                    .or_else(|| st.active_route.as_ref().map(|r| r.model.clone()));
                // A stopped or failed turn keeps what had already streamed in.
                let partial = std::mem::take(&mut st.streaming_text);
                let content =
                    if summary.status == ChatTurnStatus::Answered || partial.trim().is_empty() {
                        summary.text
                    } else {
                        format!("{}\n\n{}", partial.trim_end(), summary.text)
                    };
                st.active_route = None;
                st.pending_permission = None;
                st.busy = false;
                st.providers = providers;
                st.session_path = saved_to;
                if forked {
                    st.notes.push(String::from(
                        "This session was also continued elsewhere (in the terminal?), so this conversation now carries on as a new session. Both are in the history.",
                    ));
                }
                let msg_id = service.next_id();
                st.messages.push(ChatMessage {
                    id: msg_id,
                    role: ChatRole::Assistant,
                    content,
                    provider,
                    model,
                    route_reason,
                    tool_calls,
                    thinking,
                    changed_files: summary.changed_files,
                    status: summary.status,
                    usage: summary.usage,
                    attachments: Vec::new(),
                });
                service.maybe_request_title(&st);
            }
            if let Some(tx) = &service.usage_signal {
                let _ = tx.try_send(SourceId::ClaudeGatewayLog);
            }
            service.emit_full_state();
            service.run_next_queued();
        });
    }

    /// Cancels the active turn if one is running.
    pub fn cancel_turn(&self) -> ChatSessionState {
        let cancel = {
            self.cancel
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        };
        if let Some(token) = cancel {
            token.cancel();
        }
        self.state()
    }

    /// Answers a pending tool approval request.
    pub fn answer_permission(&self, reply: ChatPermissionReply) -> Result<(), CommandError> {
        if resolve_permission(&self.pending_perms, &reply.request_id, reply.decision) {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if st
                .pending_permission
                .as_ref()
                .is_some_and(|p| p.request_id == reply.request_id)
            {
                st.pending_permission = None;
            }
            drop(st);
            self.emit_full_state();
            Ok(())
        } else {
            Err(CommandError::InvalidArgument)
        }
    }

    /// Changes the active workspace directory and rebuilds the engine (only when idle).
    pub async fn set_workspace(&self, path: String) -> Result<ChatSessionState, CommandError> {
        let dir = PathBuf::from(path.trim());
        if !dir.is_dir() {
            return Err(CommandError::InvalidArgument);
        }
        {
            let st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if st.busy {
                return Err(CommandError::Busy);
            }
        }
        let canonical = std::fs::canonicalize(&dir).unwrap_or(dir);
        self.switch_workspace(canonical).await;
        self.emit_full_state();
        Ok(self.state())
    }

    /// Starts a fresh engine in `dir` with the current settings and an empty conversation.
    /// The engine is held while the new one is built, so a setting changed meanwhile is kept
    /// for the new engine rather than given to the old one.
    async fn switch_workspace(&self, dir: PathBuf) {
        let mut eng_guard = self.engine.lock().await;
        let (mode, orchestrate, pin, routing_enabled) = {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            st.workspace = dir.to_string_lossy().into_owned();
            st.messages.clear();
            self.reset_title(&mut st);
            st.session_path = None;
            st.notes.clear();
            st.active_route = None;
            self.settings_for_build(&mut st)
        };
        let built = build_engine(dir, mode, orchestrate, &pin, routing_enabled).await;
        let providers = provider_statuses(&built.engine);
        *eng_guard = Some(built.engine);
        self.apply_pending(&mut eng_guard);
        drop(eng_guard);
        let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        st.jev_key_present = built.jev_key_present;
        st.providers = providers;
    }

    /// One page of the saved sessions of every folder, the open one marked: newest first
    /// with the pinned ones on the first page, or with a `query`, the sessions whose words
    /// match it, best match first. `cursor` is the previous page's `next_cursor`.
    pub async fn history(
        &self,
        query: Option<String>,
        cursor: Option<String>,
        limit: usize,
        archived: bool,
    ) -> ChatHistoryPage {
        let current = self.state().session_path.map(PathBuf::from);
        let limit = limit.clamp(1, HISTORY_PAGE_MAX);
        tokio::task::spawn_blocking(move || {
            if archived {
                return archived_history(current.as_deref(), limit);
            }
            history_page(
                current.as_deref(),
                query.as_deref(),
                cursor.as_deref(),
                limit,
            )
        })
        .await
        .unwrap_or(ChatHistoryPage {
            entries: Vec::new(),
            next_cursor: None,
        })
    }

    /// Pins, archives or tags the saved session at `path` (one of [`Self::history`]), in the
    /// session store the terminal's `/sessions` shares. Returns the entry as it is now.
    pub async fn mark_session(
        &self,
        path: String,
        mark: ChatSessionMark,
    ) -> Result<ChatHistoryEntry, String> {
        let current = self.state().session_path;
        tokio::task::spawn_blocking(move || {
            let key = PathBuf::from(&path);
            mark_session(&key, &mark)?;
            let mut entry = history_entry(&key).ok_or("the session is gone")?;
            entry.current = current.as_deref() == Some(path.as_str());
            Ok(entry)
        })
        .await
        .unwrap_or_else(|_| Err(String::from("could not change the session")))
    }

    /// Opens the saved session at `path` (one of [`Self::history`]): moves to its folder when
    /// needed, loads its conversation, and carries on from it with the next message. If the
    /// terminal saves the same session meanwhile, this one continues as a new session rather
    /// than overwrite those turns (the session database tells by revision).
    pub async fn open_session(&self, path: String) -> Result<ChatSessionState, CommandError> {
        if self.state().busy {
            return Err(CommandError::Busy);
        }
        let wanted = PathBuf::from(&path);
        let entry = tokio::task::spawn_blocking(move || history_entry(&wanted))
            .await
            .map_err(|_| CommandError::Internal)?
            .ok_or(CommandError::InvalidArgument)?;
        let project = PathBuf::from(&entry.project);
        if !project.is_dir() {
            return Err(CommandError::InvalidArgument);
        }
        let project = std::fs::canonicalize(&project).unwrap_or(project);
        let _ = self.ensure_engine().await;
        if Path::new(&self.state().workspace) != project.as_path() {
            self.switch_workspace(project).await;
        }
        let mut eng_guard = self.lock_engine().await;
        let eng = eng_guard.as_mut().ok_or(CommandError::Internal)?;
        resume_session(eng, Path::new(&entry.path))?;
        let messages = transcript(eng, || self.next_id());
        let saved_to = session_path(eng);
        drop(eng_guard);
        {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            self.reset_title(&mut st);
            // A saved session already has its title; don't write another.
            self.title_asked.store(true, Ordering::SeqCst);
            st.title = Some(entry.title);
            st.messages = messages;
            st.notes.clear();
            st.session_path = saved_to;
            st.streaming_text.clear();
            st.streaming_thinking.clear();
            st.streaming_tools.clear();
            st.active_route = None;
            st.pending_permission = None;
        }
        self.emit_full_state();
        Ok(self.state())
    }

    /// Updates permission mode (`Ask`, `Edit`, `Plan`, `Auto`).
    pub async fn set_mode(&self, mode: ChatMode) -> Result<ChatSessionState, CommandError> {
        Ok(self.change_settings(|st, pending| {
            st.mode = mode;
            pending.mode(mode);
        }))
    }

    /// Updates model routing pin (`Auto`, `Provider`, or `Model`). Pinning a provider whose
    /// backend rerouted an earlier turn runs the next turn on it again (as `/model` does).
    pub async fn set_pin(&self, pin: ChatPin) -> Result<ChatSessionState, CommandError> {
        Ok(self.change_settings(|st, pending| {
            st.pin = pin.clone();
            pending.pin(pin);
        }))
    }

    /// Toggles `/orchestrate` delegation.
    pub async fn set_orchestrate(&self, on: bool) -> Result<ChatSessionState, CommandError> {
        Ok(self.change_settings(|st, pending| {
            st.orchestrate = on;
            pending.orchestrate(on);
        }))
    }

    /// Records a setting change, gives it to the engine now when the engine is free, and
    /// saves it for the next session and start.
    /// When it is busy (booting, or running a turn, which keeps the settings it started
    /// with) the change is kept and applied before the next turn; the returned state says so
    /// with `settings_pending`.
    fn change_settings(
        &self,
        change: impl FnOnce(&mut ChatSessionState, &mut PendingSettings),
    ) -> ChatSessionState {
        {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            change(
                &mut st,
                &mut self.pending.lock().unwrap_or_else(PoisonError::into_inner),
            );
            st.settings_pending = true;
        }
        if let Ok(mut eng_guard) = self.engine.try_lock() {
            self.apply_pending(&mut eng_guard);
        }
        self.emit_full_state();
        self.save_choices();
        self.state()
    }

    /// Saves the mode, Orchestrate switch and pin off the async runtime. Each save writes
    /// the choices as they are when it runs, one save at a time, so the last change made is
    /// the one kept.
    fn save_choices(&self) {
        let service = self.clone();
        self.rt.spawn_blocking(move || {
            let _one_at_a_time = service
                .save_lock
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let choices = service
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .choices();
            service.choices.save(&choices);
        });
    }

    /// Clears the current conversation (`/new`).
    pub async fn new_session(&self) -> Result<ChatSessionState, CommandError> {
        {
            let st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if st.busy {
                return Err(CommandError::Busy);
            }
        }
        {
            let mut eng_guard = self.lock_engine().await;
            if let Some(eng) = eng_guard.as_mut() {
                eng.new_session();
            }
        }
        {
            let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            st.messages.clear();
            self.reset_title(&mut st);
            st.session_path = None;
            st.notes.clear();
            st.streaming_text.clear();
            st.streaming_thinking.clear();
            st.streaming_tools.clear();
            st.active_route = None;
            st.pending_permission = None;
        }
        self.emit_full_state();
        Ok(self.state())
    }

    /// Lists visible subdirectories under `path` (or the current workspace when `None`).
    pub fn list_dirs(&self, path: Option<String>) -> Result<ChatDirListing, CommandError> {
        let target = match path {
            Some(p) if !p.trim().is_empty() => PathBuf::from(p.trim()),
            _ => PathBuf::from(&self.state().workspace),
        };
        let canonical =
            std::fs::canonicalize(&target).map_err(|_| CommandError::InvalidArgument)?;
        if !canonical.is_dir() {
            return Err(CommandError::InvalidArgument);
        }
        let parent = canonical.parent().map(|p| p.to_string_lossy().into_owned());
        let mut dirs = Vec::new();
        let entries = std::fs::read_dir(&canonical).map_err(|_| CommandError::Io)?;
        for entry in entries.flatten() {
            let child = entry.path();
            if !child.is_dir() {
                continue;
            }
            let Some(name) = child.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            dirs.push(child.to_string_lossy().into_owned());
        }
        dirs.sort();
        Ok(ChatDirListing {
            current: canonical.to_string_lossy().into_owned(),
            parent,
            dirs,
        })
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;
    use jev_chat_core::ipc::ChatEdit;

    /// Points the engine's state folder (`XDG_STATE_HOME`) at a scratch folder for this test
    /// binary, so engines started by tests never write into the user's real sessions, usage
    /// ledger or logs. Every test that starts an engine calls this first.
    fn isolate_state() {
        static STATE: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
        STATE.get_or_init(|| {
            let dir = tempfile::tempdir().unwrap();
            std::env::set_var("XDG_STATE_HOME", dir.path());
            dir
        });
    }

    fn row(summary: &str, ok: Option<bool>, edit: Option<ChatEdit>) -> ChatToolCall {
        ChatToolCall {
            summary: summary.to_owned(),
            ok,
            output_preview: None,
            edit,
        }
    }

    #[test]
    fn an_edit_waits_for_its_result_on_the_same_row() {
        let edit = ChatEdit {
            path: "a.txt".into(),
            removed: vec![],
            added: vec!["hi".into()],
        };
        let mut tools = Vec::new();
        merge_tool(&mut tools, &row("Write a.txt", None, None));
        merge_tool(&mut tools, &row(TOOL_EDIT, None, Some(edit.clone())));
        assert_eq!(tools.len(), 1);
        assert_eq!(
            tools[0].ok, None,
            "not done before the approval and the result"
        );
        assert_eq!(tools[0].edit.as_ref(), Some(&edit));
        merge_tool(&mut tools, &row(TOOL_RESULT, Some(false), None));
        assert_eq!((tools.len(), tools[0].ok), (1, Some(false)));
    }

    use crate::engine_bridge::{to_engine_mode, to_engine_pin};
    use crate::settings::MemoryChoices;
    use jev_chat_core::choices::ChatChoices;
    use jev_usage_core::provider::ProviderKey;

    /// A service in `dir` that saves its choices in memory, starting from the defaults.
    fn start_in(dir: &Path, rt: &tokio::runtime::Runtime) -> ChatServiceHandle {
        let store = Arc::new(MemoryChoices::default());
        ChatServiceHandle::start(dir.to_path_buf(), store, None, rt.handle().clone())
    }

    fn codex() -> ChatPin {
        ChatPin::Provider {
            provider: ProviderKey::Codex,
        }
    }

    /// The engine's own mode, pin and orchestrate, comparable with [`wanted`].
    fn engine_settings(eng: &EngineHandle) -> String {
        format!("{:?} {:?} {}", eng.mode(), eng.pin(), eng.orchestrate())
    }

    /// What the engine has once it runs with these UI settings.
    fn wanted(mode: ChatMode, pin: &ChatPin, on: bool) -> String {
        format!("{:?} {:?} {on}", to_engine_mode(mode), to_engine_pin(pin))
    }

    /// Changes all three away from their defaults (Auto, no pin, Orchestrate on).
    async fn change_all(handle: &ChatServiceHandle) -> ChatSessionState {
        handle.set_mode(ChatMode::Plan).await.unwrap();
        handle.set_pin(codex()).await.unwrap();
        handle.set_orchestrate(false).await.unwrap()
    }

    #[test]
    fn changes_made_during_a_turn_reach_the_next_turn() {
        isolate_state();
        let tmp = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let handle = start_in(tmp.path(), &rt);
        rt.block_on(async {
            handle.ensure_engine().await.unwrap();
            // A running turn holds the engine.
            let turn = handle.engine.lock().await;
            let st = change_all(&handle).await;
            assert_eq!(
                (st.mode, st.pin.clone(), st.orchestrate),
                (ChatMode::Plan, codex(), false)
            );
            assert!(
                st.settings_pending,
                "the UI is told the change applies from the next turn"
            );
            let running = engine_settings(turn.as_ref().unwrap());
            assert_eq!(
                running,
                wanted(ChatMode::Auto, &ChatPin::Auto, true),
                "the running turn keeps its settings"
            );
            drop(turn);

            // The next turn takes the engine the way `send_prompt` does.
            let next = handle.lock_engine().await;
            assert_eq!(
                engine_settings(next.as_ref().unwrap()),
                wanted(ChatMode::Plan, &codex(), false)
            );
            drop(next);
            assert!(!handle.state().settings_pending);

            // With the engine free, a change applies at once.
            let st = handle.set_mode(ChatMode::Ask).await.unwrap();
            assert!(!st.settings_pending);
            let eng = handle.engine.lock().await;
            assert_eq!(eng.as_ref().unwrap().mode(), to_engine_mode(ChatMode::Ask));
        });
    }

    #[test]
    fn a_new_install_starts_in_auto_with_orchestrate_on() {
        isolate_state();
        let tmp = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let handle = start_in(tmp.path(), &rt);
        let st = handle.state();
        assert_eq!(
            (st.mode, st.pin, st.orchestrate),
            (ChatMode::Auto, ChatPin::Auto, true)
        );
        rt.block_on(async {
            handle.ensure_engine().await.unwrap();
            let eng = handle.engine.lock().await;
            assert_eq!(
                engine_settings(eng.as_ref().unwrap()),
                wanted(ChatMode::Auto, &ChatPin::Auto, true)
            );
        });
    }

    #[test]
    fn the_saved_choices_start_the_chat_and_every_change_is_saved() {
        isolate_state();
        let tmp = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let saved = ChatChoices {
            mode: ChatMode::Ask,
            orchestrate: false,
            pin: codex(),
        };
        let store = Arc::new(MemoryChoices::new(saved.clone()));
        let handle = ChatServiceHandle::start(
            tmp.path().to_path_buf(),
            Arc::<MemoryChoices>::clone(&store),
            None,
            rt.handle().clone(),
        );
        assert_eq!(handle.state().choices(), saved);
        let changed = ChatChoices {
            mode: ChatMode::Plan,
            orchestrate: true,
            pin: ChatPin::Auto,
        };
        rt.block_on(async {
            handle.ensure_engine().await.unwrap();
            {
                let eng = handle.engine.lock().await;
                assert_eq!(
                    engine_settings(eng.as_ref().unwrap()),
                    wanted(ChatMode::Ask, &codex(), false),
                    "the engine boots with the saved choices"
                );
            }

            handle.set_mode(ChatMode::Plan).await.unwrap();
            handle.set_orchestrate(true).await.unwrap();
            handle.set_pin(ChatPin::Auto).await.unwrap();
            for _ in 0..1000 {
                if store.load() == changed {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
            assert_eq!(store.load(), changed);

            // A new session keeps them.
            let st = handle.new_session().await.unwrap();
            assert_eq!(st.choices(), changed);
        });
        // So does the next start.
        let restarted =
            ChatServiceHandle::start(tmp.path().to_path_buf(), store, None, rt.handle().clone());
        assert_eq!(restarted.state().choices(), changed);
    }

    #[test]
    fn changes_made_while_the_engine_boots_reach_the_first_turn() {
        isolate_state();
        let tmp = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let handle = start_in(tmp.path(), &rt);
        rt.block_on(async {
            // Startup boot holds the engine lock with no engine built yet: wait until it does
            // (or has finished), then change everything.
            for _ in 0..1000 {
                if handle.engine.try_lock().is_err() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
            let st = change_all(&handle).await;
            assert_eq!(
                (st.mode, st.pin, st.orchestrate),
                (ChatMode::Plan, codex(), false)
            );
            handle.ensure_engine().await.unwrap();
            // Checked under the bare lock: boot itself handed over the changes.
            let eng = handle.engine.lock().await;
            assert_eq!(
                engine_settings(eng.as_ref().unwrap()),
                wanted(ChatMode::Plan, &codex(), false)
            );
            drop(eng);
            assert!(!handle.state().settings_pending);
        });
    }

    #[test]
    fn a_change_during_a_workspace_switch_reaches_the_new_engine() {
        isolate_state();
        let tmp = tempfile::tempdir().unwrap();
        let other = tmp.path().join("other");
        std::fs::create_dir(&other).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let handle = start_in(tmp.path(), &rt);
        rt.block_on(async {
            handle.ensure_engine().await.unwrap();
            let switching = {
                let h = handle.clone();
                tokio::spawn(async move { h.switch_workspace(other).await })
            };
            for _ in 0..1000 {
                if handle.state().workspace.ends_with("other") {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
            change_all(&handle).await;
            switching.await.unwrap();
            let eng = handle.engine.lock().await;
            assert_eq!(
                engine_settings(eng.as_ref().unwrap()),
                wanted(ChatMode::Plan, &codex(), false)
            );
        });
    }

    #[test]
    fn a_message_sent_during_a_turn_is_queued_in_order_and_can_be_taken_back() {
        isolate_state();
        let tmp = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let handle = start_in(tmp.path(), &rt);
        rt.block_on(async {
            // A running turn.
            handle.state.lock().unwrap().busy = true;
            handle.send_prompt("first".into(), Vec::new()).await.unwrap();
            let st = handle.send_prompt("  second ".into(), Vec::new()).await.unwrap();
            let queued: Vec<&str> = st.queued.iter().map(|m| m.prompt.as_str()).collect();
            assert_eq!(queued, ["first", "second"]);
            assert!(st.messages.is_empty(), "nothing was sent yet");
            assert!(handle.send_prompt("   ".into(), Vec::new()).await.is_err());
            let first = st.queued[0].id;
            let st = handle.unqueue(first).unwrap();
            assert_eq!(st.queued.len(), 1);
            assert!(handle.unqueue(first).is_err(), "already gone");
            // While busy nothing starts; once free the next one does.
            assert!(!handle.run_next_queued());
            handle.state.lock().unwrap().busy = false;
            assert!(handle.run_next_queued());
            let st = handle.state();
            assert!(st.busy && st.queued.is_empty());
            assert_eq!(st.messages[0].content, "second");
            handle.cancel_turn();
        });
    }

    #[test]
    fn an_edit_with_no_tool_row_gets_its_own() {
        let edit = ChatEdit {
            path: "b.rs".into(),
            removed: vec![],
            added: vec![],
        };
        let mut tools = Vec::new();
        merge_tool(&mut tools, &row(TOOL_EDIT, None, Some(edit)));
        assert_eq!(tools[0].summary, "Edit b.rs");
    }
}
