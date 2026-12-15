//! Typed IPC models for the integrated coding-agent chat tab.

use crate::choices::ChatChoices;
use jev_usage_core::provider::ProviderKey;
use serde::{Deserialize, Serialize};

/// Permission mode controlling tool and edit approvals during a turn.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ChatMode {
    /// Ask before every edit and command.
    Ask,
    /// Accept file edits, ask before shell commands.
    Edit,
    /// Read and plan only; no file or shell mutations.
    Plan,
    /// Accept edits and tool calls without asking (a new install's mode).
    #[default]
    Auto,
}

/// Optional manual override for model routing.
#[derive(Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatPin {
    /// Route automatically across usable providers.
    #[default]
    Auto,
    /// Restrict routing to one provider's models.
    Provider {
        /// The pinned provider.
        provider: ProviderKey,
    },
    /// Pin one exact model id.
    Model {
        /// The provider owning the model.
        provider: ProviderKey,
        /// The catalog model id.
        model: String,
    },
}

/// Speaker role of a transcript entry.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    /// Prompt sent by the user.
    User,
    /// Reply from an assistant model.
    Assistant,
    /// Engine diagnostic or status note.
    System,
}

/// Terminal outcome of one turn.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ChatTurnStatus {
    /// Answered cleanly.
    Answered,
    /// Ended with an error.
    Failed,
    /// Stopped by the user.
    Cancelled,
    /// No eligible model could take the turn.
    NoRoute,
}

/// User decision for a pending tool permission request.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ChatDecision {
    /// Allow this single tool invocation.
    Allow,
    /// Allow and persist the rule/folder when offered.
    AllowAlways,
    /// Deny the tool invocation.
    Deny,
}

/// A line diff preview emitted by an edit tool call.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatEdit {
    /// Target file path.
    pub path: String,
    /// Removed lines.
    pub removed: Vec<String>,
    /// Added lines.
    pub added: Vec<String>,
}

/// One tool call observed during a turn.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatToolCall {
    /// Human-readable one-line summary (e.g. `Bash cargo test`).
    pub summary: String,
    /// Result flag once completed (`None` while running or if not reported).
    pub ok: Option<bool>,
    /// Short preview of tool output, if any.
    pub output_preview: Option<String>,
    /// File edit diff preview, if any.
    pub edit: Option<ChatEdit>,
}

/// Routing decision selected for the active or completed turn.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatRouteInfo {
    /// Chosen provider.
    pub provider: ProviderKey,
    /// Chosen model identifier.
    pub model: String,
    /// Task category reported by Jev.
    pub task: String,
    /// Plain-English routing rationale.
    pub reason: String,
    /// Whether this turn switched away from the previous turn's provider.
    pub switched_provider: bool,
}

/// Token counts reported for a completed turn.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatUsage {
    /// Input tokens consumed.
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub input_tokens: u64,
    /// Output tokens produced.
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub output_tokens: u64,
    /// Tokens read from prompt cache.
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub cache_read_tokens: u64,
    /// Context size of the turn's last request, when reported by the provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub context_tokens: Option<u64>,
    /// Context window of the model that handled the turn, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub context_window: Option<u64>,
}

/// What an attachment is, which decides how it reaches the model.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ChatAttachmentKind {
    /// A picture (PNG, JPEG, GIF, WebP): sent to the model as an image.
    Image,
    /// Text, code or a PDF: the model is given its path to read.
    File,
    /// Text pasted into the composer, kept as a file so the prompt stays short.
    Text,
}

/// A file going with a message. The path is absolute; pasted content is staged in the app's
/// state folder first, so every attachment is a file on disk by the time it is sent.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatAttachment {
    /// The name shown on its chip.
    pub name: String,
    /// Absolute path of the file.
    pub path: String,
    /// How it reaches the model.
    pub kind: ChatAttachmentKind,
    /// Size in bytes.
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub bytes: u64,
    /// Line count, for text (pasted text shows "84 lines" rather than a size).
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub lines: Option<u64>,
}

/// The answer to one file offered as an attachment: taken, or refused with the reason the
/// chip shows ("212 MB · over 20 MB").
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ChatAttachResult {
    /// The file can go with the message.
    Ready {
        /// What will be sent.
        attachment: ChatAttachment,
    },
    /// The file can't be attached.
    Refused {
        /// The file's name.
        name: String,
        /// Size in bytes, when it could be read.
        #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
        bytes: Option<u64>,
        /// Why, in a few words: "over 20 MB", "not a file", "not found".
        reason: String,
    },
}

/// One saved session in the chat history, from every folder, the desktop or the terminal.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatHistoryEntry {
    /// The session file, which identifies it (pass it to `chat_open`).
    pub path: String,
    /// The folder it ran in.
    pub project: String,
    /// Its name, else what was first asked.
    pub title: String,
    /// When it was last saved (ms since the epoch).
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub saved_ms: u64,
    /// Logged turns.
    pub turns: u32,
    /// Providers that answered, in the order they first did.
    pub providers: Vec<ProviderKey>,
    /// Pinned (here or with `/sessions pin` in the terminal): listed first.
    pub pinned: bool,
    /// Its tags, sorted (one lowercase word each).
    pub tags: Vec<String>,
    /// Archived: left out of the default list (`chat_history` with `archived` lists them).
    pub archived: bool,
    /// The session open in the chat now.
    pub current: bool,
}

/// A change to a saved session's marks, shared with the terminal's `/sessions`.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatSessionMark {
    /// Pin or unpin: pinned sessions are listed first and never pruned.
    Pin {
        /// Pinned after the change.
        on: bool,
    },
    /// Archive or restore.
    Archive {
        /// Archived after the change.
        on: bool,
    },
    /// Add a tag (one word of letters, digits, `-`, `_`, `.`; at most 32; `#` is dropped).
    Tag {
        /// The tag.
        tag: String,
    },
    /// Remove a tag.
    Untag {
        /// The tag.
        tag: String,
    },
}

/// A chat the person left while its turn ran: it carries on out of sight, and the sessions
/// list shows it until it is brought back.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatBackgroundSession {
    /// Which chat it is (pass it to `chat_show`).
    pub chat_id: u32,
    /// Its title, or its first message until it has one.
    pub title: String,
    /// The file it saves to; `None` until its first turn is saved.
    pub session_path: Option<String>,
    /// Its folder.
    pub workspace: String,
    /// True while its turn (or a message queued after it) still runs.
    pub busy: bool,
    /// True while a tool approval in it waits for the person.
    pub waiting: bool,
    /// What it did in its running turn (or its last one, when idle), oldest first.
    #[serde(default)]
    pub tools: Vec<ChatToolCall>,
    /// What it said in that turn so far.
    #[serde(default)]
    pub said: String,
    /// Who answers the running turn, or answered the last one.
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub route: Option<ChatRouteInfo>,
    /// The approval it waits on, while it does.
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub pending_permission: Option<ChatPermissionPrompt>,
}

/// A message sent while a turn was running: it runs after that turn, in order.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatQueuedMessage {
    /// Its id (pass it to `chat_unqueue`).
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub id: u64,
    /// What was typed.
    pub prompt: String,
    /// The files that go with it.
    pub attachments: Vec<ChatAttachment>,
}

/// One page of the chat history.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatHistoryPage {
    /// The sessions on this page (the first page starts with the pinned ones).
    pub entries: Vec<ChatHistoryEntry>,
    /// Pass back as `cursor` for the next page; `None` at the end.
    pub next_cursor: Option<String>,
}

/// One entry in the chat transcript.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatMessage {
    /// Monotonic entry id within the session.
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub id: u64,
    /// Who produced the entry.
    pub role: ChatRole,
    /// Markdown or plain text body.
    pub content: String,
    /// Answering provider, for assistant messages.
    pub provider: Option<ProviderKey>,
    /// Answering model id, for assistant messages.
    pub model: Option<String>,
    /// Routing summary attached to this turn.
    pub route_reason: Option<String>,
    /// Tool calls executed during this turn.
    pub tool_calls: Vec<ChatToolCall>,
    /// Collected reasoning summary, if any.
    pub thinking: Option<String>,
    /// Files modified in the workspace during this turn.
    pub changed_files: Vec<String>,
    /// Outcome of the turn.
    pub status: ChatTurnStatus,
    /// Token usage, when reported.
    pub usage: Option<ChatUsage>,
    /// Files sent with a user message, in the order attached.
    #[serde(default)]
    pub attachments: Vec<ChatAttachment>,
    /// When the message was sent (the turn's ask, for both of its messages), in milliseconds
    /// since the Unix epoch; `None` when unknown, as in a session saved before times were kept.
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub at_ms: Option<u64>,
    /// How long the turn took, in milliseconds, on a finished assistant message whose time was
    /// kept.
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub took_ms: Option<u64>,
}

/// Pending tool permission prompt waiting for user confirmation.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatPermissionPrompt {
    /// Unique request id to echo in [`ChatPermissionReply`].
    pub request_id: String,
    /// Tool name (e.g. `Bash`, `Edit`).
    pub tool: String,
    /// Command or file path summary.
    pub summary: String,
    /// Path outside allowed folders, when applicable.
    pub blocked_path: Option<String>,
    /// Whether "Allow always" is offered by policy.
    pub can_always: bool,
    /// Label explaining what "Allow always" saves.
    pub always_label: Option<String>,
    /// The change an edit or write would make, shown as a diff in the approval.
    #[serde(default)]
    pub edit: Option<ChatEdit>,
}

/// User response to a pending tool permission prompt.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatPermissionReply {
    /// Matching [`ChatPermissionPrompt::request_id`].
    pub request_id: String,
    /// Chosen action.
    pub decision: ChatDecision,
}

/// A question an MCP server asks the person through the agent (an MCP elicitation), from any
/// provider whose CLI passes it on (Claude Code, Codex). Never settled by permission mode.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatElicitationPrompt {
    /// Unique request id to echo in [`ChatElicitationReply`].
    pub request_id: String,
    /// The MCP server that asks.
    pub server: String,
    /// What it asks, in its own words.
    pub message: String,
    /// The form to fill in; empty for a plain yes or no, a link, or a question that can't be shown.
    pub fields: Vec<ChatElicitationField>,
    /// A link the server wants opened, for a link question.
    pub url: Option<String>,
    /// Why the question can't be shown as a form, when it can't; it can then only be declined.
    pub unsupported: Option<String>,
}

/// One field of an MCP server's form.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatElicitationField {
    /// The key the answer is sent under.
    pub name: String,
    /// Label to show.
    pub title: String,
    /// Help text, possibly empty.
    pub description: String,
    /// Whether it must be filled in.
    pub required: bool,
    /// What kind of value it takes.
    pub kind: ChatFieldKind,
    /// The choices, for [`ChatFieldKind::Choice`].
    pub choices: Vec<String>,
    /// The server's default, as text; empty when none.
    pub default: String,
}

/// The kind of value an MCP form field takes.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ChatFieldKind {
    /// Free text.
    Text,
    /// One of [`ChatElicitationField::choices`].
    Choice,
    /// `true` or `false`.
    Boolean,
    /// A whole number.
    Integer,
    /// Any number.
    Number,
}

/// How the person answered an MCP server's question.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ChatElicitationAction {
    /// Send the form (or confirm the link was opened).
    Accept,
    /// Say no; the server is told so.
    Decline,
    /// Dismiss without an answer.
    Cancel,
}

/// One filled-in form field, as typed.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatElicitationValue {
    /// [`ChatElicitationField::name`].
    pub name: String,
    /// The value as text (`true`/`false` for a boolean); checked against the field.
    pub value: String,
}

/// User response to a pending MCP server question.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatElicitationReply {
    /// Matching [`ChatElicitationPrompt::request_id`].
    pub request_id: String,
    /// Chosen action.
    pub action: ChatElicitationAction,
    /// The form's values, for [`ChatElicitationAction::Accept`].
    pub values: Vec<ChatElicitationValue>,
}

/// Provider availability as reported by the routing runtime.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatProviderStatus {
    /// Provider key.
    pub provider: ProviderKey,
    /// True when ready to run turns.
    pub ready: bool,
    /// Short diagnostic text.
    pub detail: String,
    /// Active plan name when known.
    pub plan: Option<String>,
}

/// Model option offered in the model pin menu.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatCatalogModel {
    /// Owning provider.
    pub provider: ProviderKey,
    /// Model id.
    pub id: String,
}

/// Listing of subdirectories for the built-in workspace folder picker.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatDirListing {
    /// Canonical path of the directory being listed.
    pub current: String,
    /// Parent directory path, if any.
    pub parent: Option<String>,
    /// Immediate visible subdirectories (sorted).
    pub dirs: Vec<String>,
}

/// Full state snapshot of the desktop coding-agent chat tab.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ChatSessionState {
    /// Active workspace folder path.
    pub workspace: String,
    /// The session's other repositories (a multi-repo session): every turn may read and edit
    /// them besides `workspace`.
    #[serde(default)]
    pub other_folders: Vec<String>,
    /// The folder this session worked in when it was saved, now gone (its worktree was
    /// removed): it opened in `workspace` instead. `None` for any other session.
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub gone_folder: Option<String>,
    /// Current permission mode.
    pub mode: ChatMode,
    /// Current model pin.
    pub pin: ChatPin,
    /// Whether multi-provider task routing is enabled.
    pub routing_enabled: bool,
    /// Whether `/orchestrate` delegation is enabled.
    pub orchestrate: bool,
    /// True while a mode, pin or orchestrate change above has not reached the engine yet
    /// because it was busy (starting up, or running a turn, which keeps the settings it
    /// started with). The change applies from the next turn.
    pub settings_pending: bool,
    /// True when `JEV_API_KEY` or `TYPESAFE_API_KEY` is configured.
    pub jev_key_present: bool,
    /// A short title a model wrote for the session after its first reply; `None` until then
    /// (or when no model could write one), and the UI falls back to the first prompt.
    pub title: Option<String>,
    /// The file the open session saves to; `None` until its first turn is saved.
    pub session_path: Option<String>,
    /// True while a turn is currently running.
    pub busy: bool,
    /// Active route chosen for the in-flight turn.
    pub active_route: Option<ChatRouteInfo>,
    /// Assistant answer text streamed so far in the active turn.
    pub streaming_text: String,
    /// Reasoning text streamed so far in the active turn.
    pub streaming_thinking: String,
    /// Tool calls observed so far in the active turn.
    pub streaming_tools: Vec<ChatToolCall>,
    /// Status/failover notes for the active turn.
    pub notes: Vec<String>,
    /// Active tool approval waiting on user input.
    pub pending_permission: Option<ChatPermissionPrompt>,
    /// An MCP server's question waiting on user input.
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub pending_elicitation: Option<ChatElicitationPrompt>,
    /// Completed transcript entries.
    pub messages: Vec<ChatMessage>,
    /// Messages sent during the running turn, run after it in order.
    pub queued: Vec<ChatQueuedMessage>,
    /// Live provider readiness list.
    pub providers: Vec<ChatProviderStatus>,
    /// Catalog models available for pinning.
    pub models: Vec<ChatCatalogModel>,
    /// Which open chat this is; it changes when another chat comes to the front, so a turn
    /// that ends out of sight is not taken for this chat's.
    #[serde(default)]
    pub chat_id: u32,
    /// Chats left while their turn ran, still open behind this one.
    #[serde(default)]
    pub background: Vec<ChatBackgroundSession>,
}

impl ChatSessionState {
    /// A new chat in `workspace` with `choices` (mode, Orchestrate, pin), nothing said yet.
    pub fn fresh(workspace: String, models: Vec<ChatCatalogModel>, choices: ChatChoices) -> Self {
        let ChatChoices {
            mode,
            orchestrate,
            pin,
        } = choices;
        Self {
            workspace,
            other_folders: Vec::new(),
            gone_folder: None,
            mode,
            pin,
            routing_enabled: true,
            orchestrate,
            settings_pending: false,
            jev_key_present: false,
            title: None,
            session_path: None,
            busy: false,
            active_route: None,
            streaming_text: String::new(),
            streaming_thinking: String::new(),
            streaming_tools: Vec::new(),
            notes: Vec::new(),
            pending_permission: None,
            pending_elicitation: None,
            messages: Vec::new(),
            queued: Vec::new(),
            providers: Vec::new(),
            models,
            chat_id: 0,
            background: Vec::new(),
        }
    }

    /// The mode, Orchestrate switch and pin this chat runs with, as they are saved.
    pub fn choices(&self) -> ChatChoices {
        ChatChoices {
            mode: self.mode,
            orchestrate: self.orchestrate,
            pin: self.pin.clone(),
        }
    }
}

/// Live events emitted from Rust to the chat UI over `"chat_event"`.
#[derive(Clone, Eq, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatEvent {
    /// Full state synchronization.
    State {
        /// Latest state.
        state: Box<ChatSessionState>,
    },
    /// Streamed assistant text delta.
    TextDelta {
        /// Appended text chunk.
        text: String,
    },
    /// Streamed reasoning text delta.
    ThinkingDelta {
        /// Appended reasoning chunk.
        text: String,
    },
    /// Route selected for the current attempt.
    RouteChosen {
        /// Route details.
        route: ChatRouteInfo,
    },
    /// A failed attempt's partial streamed output was discarded before retrying on another model.
    AttemptReset,
    /// Tool call started or updated.
    ToolActivity {
        /// Tool call event.
        tool: ChatToolCall,
    },
    /// Diagnostic or failover note.
    Note {
        /// Line text.
        line: String,
    },
    /// Tool call waiting on user decision.
    PermissionRequested {
        /// Prompt details.
        prompt: ChatPermissionPrompt,
    },
    /// Pending permission was settled or withdrawn.
    PermissionCleared {
        /// Cleared request id.
        request_id: String,
    },
    /// An MCP server asks the person something.
    ElicitationRequested {
        /// The question.
        prompt: ChatElicitationPrompt,
    },
    /// The MCP server's question was answered or withdrawn.
    ElicitationCleared {
        /// Cleared request id.
        request_id: String,
    },
}
