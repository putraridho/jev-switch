//! The commands (DESIGN 7.3): exactly these, with names fixed by the capability file. Every
//! command resolves with the generated envelope `Outcome<T>` (usage and chat) or
//! `WorkspaceOutcome<T>` (Settings › Workspace, whose refusals carry a reason to show);
//! none rejects on purpose. The outer `Result` of the async ones exists only because Tauri
//! demands one from an async command that borrows state; it is always `Ok`.

use crate::bus::TrayHost;
use jev_chat_core::ipc::{
    ChatAttachResult, ChatDirListing, ChatHistoryEntry, ChatHistoryPage, ChatMode,
    ChatPermissionReply, ChatPin, ChatSessionMark, ChatSessionState,
};
use jev_chat_core::workspace::{
    McpAddRequest, McpList, McpScope, McpTargetPreview, PermissionGroup, PermissionList,
    PermissionRemoved, PermissionRequest, SkillList, SkillPreview, SkillRegistryEntry,
    SkillSource, SkillTarget, WorkspaceOutcome,
};
use jev_chat_io::workspace;
use jev_chat_io::service::ChatServiceHandle;
use jev_usage_core::ipc::{
    CommandError, Diagnostics, HistoryQuery, HistorySeries, Outcome, RefreshTarget, Settings,
    SettingsPatch, Snapshot,
};
use jev_usage_core::update::{UpdateInfo, UpdateResult};
use jev_usage_io::http::HttpClient;
use jev_usage_io::service::{ServiceHandle, ShellFacts};
use jev_usage_io::updater;
use tauri::{AppHandle, Runtime, State};

/// The latest snapshot; always `ok`.
#[tauri::command]
pub fn get_snapshot(svc: State<'_, ServiceHandle>) -> Outcome<Snapshot> {
    crate::window::first_snapshot_served();
    Outcome::Ok {
        value: svc.snapshot(),
    }
}

/// Queues a refresh and returns; the result arrives as a `snapshot` event.
#[tauri::command]
pub async fn refresh(
    svc: State<'_, ServiceHandle>,
    target: RefreshTarget,
) -> Result<Outcome<()>, CommandError> {
    Ok(Outcome::from(svc.refresh(target).await))
}

/// One meter's history: at most 600 points.
#[tauri::command]
pub async fn get_history(
    svc: State<'_, ServiceHandle>,
    query: HistoryQuery,
) -> Result<Outcome<HistorySeries>, CommandError> {
    Ok(Outcome::from(svc.history(query).await))
}

/// The current settings; always `ok`.
#[tauri::command]
pub fn get_settings(svc: State<'_, ServiceHandle>) -> Outcome<Settings> {
    Outcome::Ok {
        value: svc.settings(),
    }
}

/// Applies a patch (validated in core); the shell then reconciles the autostart entry.
#[tauri::command]
pub async fn update_settings<R: Runtime>(
    app: AppHandle<R>,
    svc: State<'_, ServiceHandle>,
    patch: SettingsPatch,
) -> Result<Outcome<Settings>, CommandError> {
    let result = svc.update_settings(patch).await;
    if let Ok(settings) = &result {
        crate::autostart::apply(settings.autostart);
        crate::window::apply_zoom(&app, settings.zoom_pct);
    }
    Ok(Outcome::from(result))
}

/// Version, per-source state and store size.
#[tauri::command]
pub async fn get_diagnostics<R: Runtime>(
    _app: AppHandle<R>,
    svc: State<'_, ServiceHandle>,
) -> Result<Outcome<Diagnostics>, CommandError> {
    let facts = ShellFacts {
        app_version: env!("CARGO_PKG_VERSION"),
        tray_available: crate::bus::SessionBusTrayHost.present(),
    };
    Ok(Outcome::Ok {
        value: svc.diagnostics(facts).await,
    })
}

/// Checks GitHub for the newest `flashboard-v*` release.
#[tauri::command]
pub async fn check_update() -> Result<Outcome<UpdateInfo>, CommandError> {
    let Ok(http) = HttpClient::new() else {
        return Ok(Outcome::Error {
            error: CommandError::Internal,
        });
    };
    let result = updater::check_for_update(&http, env!("CARGO_PKG_VERSION"))
        .await
        .map(|release| release.to_ipc());
    Ok(Outcome::from(result))
}

/// Downloads, verifies (SHA-256), and installs the newest `flashboard-v*` release.
#[tauri::command]
pub async fn install_update() -> Result<Outcome<UpdateResult>, CommandError> {
    let Ok(http) = HttpClient::new() else {
        return Ok(Outcome::Error {
            error: CommandError::Internal,
        });
    };
    let release = match updater::check_for_update(&http, env!("CARGO_PKG_VERSION")).await {
        Ok(rel) => rel,
        Err(error) => return Ok(Outcome::Error { error }),
    };
    let result = updater::install_update(&http, &release)
        .await
        .map(|(res, _)| res);
    Ok(Outcome::from(result))
}

/// Current coding-agent chat session state; always `ok`.
#[tauri::command]
pub fn chat_get_state(chat: State<'_, ChatServiceHandle>) -> Outcome<ChatSessionState> {
    Outcome::Ok {
        value: chat.state(),
    }
}

/// Starts a routed coding-agent turn for `prompt` with the attachments at `attachments`
/// (paths returned by `chat_attach_data` or `chat_attach_text`).
#[tauri::command]
pub async fn chat_send(
    chat: State<'_, ChatServiceHandle>,
    prompt: String,
    attachments: Vec<String>,
) -> Result<Outcome<ChatSessionState>, CommandError> {
    Ok(Outcome::from(chat.send_prompt(prompt, attachments).await))
}

/// Keeps a dropped, picked or pasted file (`data` in base64) as an attachment.
#[tauri::command]
pub fn chat_attach_data(
    chat: State<'_, ChatServiceHandle>,
    name: String,
    data: String,
) -> Outcome<ChatAttachResult> {
    Outcome::from(chat.attach_data(&name, &data))
}

/// Keeps long pasted text as an attachment.
#[tauri::command]
pub fn chat_attach_text(
    chat: State<'_, ChatServiceHandle>,
    text: String,
) -> Outcome<ChatAttachResult> {
    Outcome::from(chat.attach_text(&text))
}

/// Cancels the active turn if running.
#[tauri::command]
pub fn chat_cancel(chat: State<'_, ChatServiceHandle>) -> Outcome<ChatSessionState> {
    Outcome::Ok {
        value: chat.cancel_turn(),
    }
}

/// Switches the active workspace directory.
#[tauri::command]
pub async fn chat_set_workspace(
    chat: State<'_, ChatServiceHandle>,
    path: String,
) -> Result<Outcome<ChatSessionState>, CommandError> {
    Ok(Outcome::from(chat.set_workspace(path).await))
}

/// Sets the tool permission mode.
#[tauri::command]
pub async fn chat_set_mode(
    chat: State<'_, ChatServiceHandle>,
    mode: ChatMode,
) -> Result<Outcome<ChatSessionState>, CommandError> {
    Ok(Outcome::from(chat.set_mode(mode).await))
}

/// Sets the model routing pin.
#[tauri::command]
pub async fn chat_set_pin(
    chat: State<'_, ChatServiceHandle>,
    pin: ChatPin,
) -> Result<Outcome<ChatSessionState>, CommandError> {
    Ok(Outcome::from(chat.set_pin(pin).await))
}

/// Toggles `/orchestrate` delegation.
#[tauri::command]
pub async fn chat_set_orchestrate(
    chat: State<'_, ChatServiceHandle>,
    on: bool,
) -> Result<Outcome<ChatSessionState>, CommandError> {
    Ok(Outcome::from(chat.set_orchestrate(on).await))
}

/// Answers a pending tool permission request.
#[tauri::command]
pub fn chat_answer_permission(
    chat: State<'_, ChatServiceHandle>,
    reply: ChatPermissionReply,
) -> Outcome<()> {
    Outcome::from(chat.answer_permission(reply))
}

/// Starts a fresh coding-agent conversation.
#[tauri::command]
pub async fn chat_new_session(
    chat: State<'_, ChatServiceHandle>,
) -> Result<Outcome<ChatSessionState>, CommandError> {
    Ok(Outcome::from(chat.new_session().await))
}

/// Lists subdirectories for the workspace folder picker.
#[tauri::command]
pub fn chat_list_dirs(
    chat: State<'_, ChatServiceHandle>,
    path: Option<String>,
) -> Outcome<ChatDirListing> {
    Outcome::from(chat.list_dirs(path))
}

/// One page of the saved chat sessions of every folder (desktop and terminal): newest
/// first, or with a `query`, the sessions whose words match it. `cursor` is the previous
/// page's `next_cursor`.
#[tauri::command]
/// With `archived`, the archived sessions instead (newest first, one page).
pub async fn chat_history(
    chat: State<'_, ChatServiceHandle>,
    query: Option<String>,
    cursor: Option<String>,
    limit: Option<u32>,
    archived: Option<bool>,
) -> Result<Outcome<ChatHistoryPage>, CommandError> {
    let limit = limit.map_or(50, |n| usize::try_from(n).unwrap_or(usize::MAX));
    Ok(Outcome::Ok {
        value: chat
            .history(query, cursor, limit, archived.unwrap_or(false))
            .await,
    })
}

/// Opens a saved session from the history and carries on from it.
#[tauri::command]
pub async fn chat_open(
    chat: State<'_, ChatServiceHandle>,
    path: String,
) -> Result<Outcome<ChatSessionState>, CommandError> {
    Ok(Outcome::from(chat.open_session(path).await))
}

/// Brings back a chat left while its turn ran (one of the state's `background`).
#[tauri::command]
pub fn chat_show(chat: State<'_, ChatServiceHandle>, chat_id: u32) -> Outcome<ChatSessionState> {
    Outcome::from(chat.show(chat_id))
}

/// Takes a queued message out before it runs (to edit it or drop it).
#[tauri::command]
pub fn chat_unqueue(chat: State<'_, ChatServiceHandle>, id: u64) -> Outcome<ChatSessionState> {
    Outcome::from(chat.unqueue(id))
}

/// Pins, archives or tags a saved session (the same marks as the terminal's `/sessions`).
#[tauri::command]
pub async fn chat_mark_session(
    chat: State<'_, ChatServiceHandle>,
    path: String,
    mark: ChatSessionMark,
) -> Result<WorkspaceOutcome<ChatHistoryEntry>, CommandError> {
    if let Err(reason) = bounded(&path, "path") {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    Ok(chat.mark_session(path, mark).await.into())
}

/// "Stop and quit": stops a running turn (what streamed is kept) and quits.
#[tauri::command]
pub fn app_quit<R: Runtime>(app: AppHandle<R>, chat: State<'_, ChatServiceHandle>) -> Outcome<()> {
    chat.cancel_all();
    app.exit(0);
    Outcome::Ok { value: () }
}

/// Opens a web link from a reply in the person's browser (only `http` and `https`); the
/// webview never follows a link itself.
#[tauri::command]
pub fn app_open_url(url: String) -> Outcome<()> {
    if crate::browser::web_address(&url).is_err() {
        return Outcome::Error { error: CommandError::InvalidArgument };
    }
    match crate::browser::open(&url) {
        Ok(()) => Outcome::Ok { value: () },
        Err(_) => Outcome::Error { error: CommandError::Internal },
    }
}

// ---------- Settings › Workspace ----------

/// The longest text a workspace command takes (a path, URL, command or rule).
const TEXT_MAX: usize = 4_096;

/// `text` when it is short and one line; else why not.
fn bounded(text: &str, what: &str) -> Result<(), String> {
    if text.len() > TEXT_MAX || text.contains(['\n', '\r', '\0']) {
        return Err(format!("the {what} is too long or not one line"));
    }
    Ok(())
}

/// Runs `job` on a blocking thread with the chat's folder and Orchestrate switch.
async fn on_workspace<T: Send + 'static>(
    chat: &ChatServiceHandle,
    job: impl FnOnce(&std::path::Path, bool) -> T + Send + 'static,
) -> Result<T, CommandError> {
    let (dir, orchestrate) = chat.workspace_scope();
    tokio::task::spawn_blocking(move || job(&dir, orchestrate))
        .await
        .map_err(|_| CommandError::Internal)
}

fn refused<T>(e: CommandError) -> WorkspaceOutcome<T> {
    WorkspaceOutcome::Refused {
        reason: format!("could not be done ({e:?})"),
    }
}

/// The chat folder's MCP servers; with `check`, asked of the provider CLIs (can take tens of
/// seconds: Claude connects to each server), else read from the configs.
#[tauri::command]
pub async fn mcp_list(
    chat: State<'_, ChatServiceHandle>,
    check: bool,
) -> Result<Outcome<McpList>, CommandError> {
    let list = on_workspace(&chat, move |dir, orch| workspace::mcp_list(dir, orch, check)).await;
    Ok(Outcome::from(list))
}

/// Forgets the kept health answers and checks every server again ("Reload" / "Reload all" /
/// "I've signed in · check again": the provider CLIs answer for all servers at once).
#[tauri::command]
pub async fn mcp_reload(
    chat: State<'_, ChatServiceHandle>,
) -> Result<Outcome<McpList>, CommandError> {
    let list = on_workspace(&chat, workspace::mcp_reload).await;
    Ok(Outcome::from(list))
}

/// What a pasted URL or command would add: its type and a name filled in.
#[tauri::command]
pub async fn mcp_preview(
    chat: State<'_, ChatServiceHandle>,
    target: String,
) -> Result<WorkspaceOutcome<McpTargetPreview>, CommandError> {
    if let Err(reason) = bounded(&target, "target") {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    let done = on_workspace(&chat, move |dir, orch| workspace::mcp_preview(dir, orch, &target)).await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}

/// Adds a server to the project's `.mcp.json`.
#[tauri::command]
pub async fn mcp_add(
    chat: State<'_, ChatServiceHandle>,
    request: McpAddRequest,
) -> Result<WorkspaceOutcome<McpList>, CommandError> {
    let fields = [&request.name, &request.target]
        .into_iter()
        .chain(request.env.iter().flat_map(|v| [&v.key, &v.value]));
    for field in fields {
        if let Err(reason) = bounded(field, "server") {
            return Ok(WorkspaceOutcome::Refused { reason });
        }
    }
    let done = on_workspace(&chat, move |dir, orch| workspace::mcp_add(dir, orch, &request)).await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}

/// Removes a server from `scope` (or the one place it is configured).
#[tauri::command]
pub async fn mcp_remove(
    chat: State<'_, ChatServiceHandle>,
    name: String,
    scope: Option<McpScope>,
) -> Result<WorkspaceOutcome<McpList>, CommandError> {
    if let Err(reason) = bounded(&name, "name") {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    let done =
        on_workspace(&chat, move |dir, orch| workspace::mcp_remove(dir, orch, &name, scope)).await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}

/// Starts the provider's sign-in for a server (it opens the browser) and returns at once.
#[tauri::command]
pub async fn mcp_login(
    chat: State<'_, ChatServiceHandle>,
    name: String,
    scope: Option<McpScope>,
) -> Result<WorkspaceOutcome<()>, CommandError> {
    if let Err(reason) = bounded(&name, "name") {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    let done =
        on_workspace(&chat, move |dir, orch| workspace::mcp_login(dir, orch, &name, scope)).await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}

/// Approves a project server for Claude (`name`), or checking the project's servers as its
/// `.mcp.json` stands now (no name).
#[tauri::command]
pub async fn mcp_approve(
    chat: State<'_, ChatServiceHandle>,
    name: Option<String>,
) -> Result<WorkspaceOutcome<McpList>, CommandError> {
    if let Some(Err(reason)) = name.as_deref().map(|n| bounded(n, "name")) {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    let done =
        on_workspace(&chat, move |dir, orch| workspace::mcp_approve(dir, orch, name.as_deref())).await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}

/// The chat folder's skills (read again from disk each time: also "Reload").
#[tauri::command]
pub async fn skills_list(
    chat: State<'_, ChatServiceHandle>,
) -> Result<Outcome<SkillList>, CommandError> {
    let list = on_workspace(&chat, |dir, _| workspace::skills_list(dir)).await;
    Ok(Outcome::from(list))
}

fn source_text(source: &SkillSource) -> Vec<&String> {
    match source {
        SkillSource::Path { path } => vec![path],
        SkillSource::Git { url, skill } => std::iter::once(url).chain(skill.as_ref()).collect(),
        SkillSource::Registry { source, skill_id } => vec![source, skill_id],
    }
}

/// Reads a skill from its source (`skills.sh` over the network).
async fn found_skill(
    chat: &ChatServiceHandle,
    source: SkillSource,
) -> Result<workspace::FoundSkill, String> {
    for text in source_text(&source) {
        bounded(text, "source")?;
    }
    if let SkillSource::Registry { source, skill_id } = &source {
        return workspace::registry_skill(source, skill_id).await;
    }
    on_workspace(chat, move |_, _| workspace::read_skill(&source))
        .await
        .map_err(|e| format!("could not be read ({e:?})"))?
}

/// The skill a source holds, shown before it is added (name, description, instructions).
#[tauri::command]
pub async fn skills_preview(
    chat: State<'_, ChatServiceHandle>,
    source: SkillSource,
) -> Result<WorkspaceOutcome<SkillPreview>, CommandError> {
    let found = match found_skill(&chat, source).await {
        Ok(found) => found,
        Err(reason) => return Ok(WorkspaceOutcome::Refused { reason }),
    };
    let done = on_workspace(&chat, move |dir, _| workspace::preview(dir, &found)).await;
    Ok(done.map_or_else(refused, |value| WorkspaceOutcome::Ok { value }))
}

/// Adds a skill from a folder, file, git URL or skills.sh, to this project or to every project,
/// under `name` (its own when absent).
#[tauri::command]
pub async fn skills_add(
    chat: State<'_, ChatServiceHandle>,
    source: SkillSource,
    target: SkillTarget,
    name: Option<String>,
) -> Result<WorkspaceOutcome<SkillList>, CommandError> {
    let found = match found_skill(&chat, source).await {
        Ok(found) => found,
        Err(reason) => return Ok(WorkspaceOutcome::Refused { reason }),
    };
    let done = on_workspace(&chat, move |dir, _| {
        workspace::install(dir, &found, target, name.as_deref())
    })
    .await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}

/// Deletes a project or user skill (plugin skills are turned off instead).
#[tauri::command]
pub async fn skills_remove(
    chat: State<'_, ChatServiceHandle>,
    name: String,
) -> Result<WorkspaceOutcome<SkillList>, CommandError> {
    if let Err(reason) = bounded(&name, "name") {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    let done = on_workspace(&chat, move |dir, _| workspace::skills_remove(dir, &name)).await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}

/// Turns a skill on or off for every project (jev-code honours it too).
#[tauri::command]
pub async fn skills_set_enabled(
    chat: State<'_, ChatServiceHandle>,
    name: String,
    enabled: bool,
) -> Result<WorkspaceOutcome<SkillList>, CommandError> {
    if let Err(reason) = bounded(&name, "name") {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    let done =
        on_workspace(&chat, move |dir, _| workspace::skills_set_enabled(dir, &name, enabled)).await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}

/// The skills.sh registry: matches for `query`, or the most installed.
#[tauri::command]
pub async fn skills_search(
    query: Option<String>,
) -> Result<WorkspaceOutcome<Vec<SkillRegistryEntry>>, CommandError> {
    if let Some(Err(reason)) = query.as_deref().map(|q| bounded(q, "search")) {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    Ok(workspace::skills_search(query.as_deref()).await.into())
}

/// The chat folder's permission rules, with the file each is in.
#[tauri::command]
pub async fn permissions_list(
    chat: State<'_, ChatServiceHandle>,
) -> Result<Outcome<PermissionList>, CommandError> {
    let list = on_workspace(&chat, |dir, _| workspace::permissions_list(dir)).await;
    Ok(Outcome::from(list))
}

fn request_text(request: &PermissionRequest) -> &String {
    match request {
        PermissionRequest::Command { command, .. } => command,
        PermissionRequest::EditsIn { folder } | PermissionRequest::ReadsIn { folder } => folder,
        PermissionRequest::Rule { rule } => rule,
        PermissionRequest::Folder { path } => path,
    }
}

/// What a New rule form would save ("Saved as Bash(npm test:*)"), checked.
#[tauri::command]
pub async fn permissions_preview(
    chat: State<'_, ChatServiceHandle>,
    request: PermissionRequest,
) -> Result<WorkspaceOutcome<String>, CommandError> {
    if let Err(reason) = bounded(request_text(&request), "rule") {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    let done =
        on_workspace(&chat, move |dir, _| workspace::permissions_preview(dir, &request)).await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}

/// Adds a rule or an extra folder to the project's `.claude/settings.local.json`.
#[tauri::command]
pub async fn permissions_add(
    chat: State<'_, ChatServiceHandle>,
    request: PermissionRequest,
) -> Result<WorkspaceOutcome<PermissionList>, CommandError> {
    if let Err(reason) = bounded(request_text(&request), "rule") {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    let done = on_workspace(&chat, move |dir, _| workspace::permissions_add(dir, &request)).await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}

/// Removes a project rule or extra folder at once; `undo` in the answer puts it back.
#[tauri::command]
pub async fn permissions_remove(
    chat: State<'_, ChatServiceHandle>,
    rule: String,
    group: PermissionGroup,
) -> Result<WorkspaceOutcome<PermissionRemoved>, CommandError> {
    if let Err(reason) = bounded(&rule, "rule") {
        return Ok(WorkspaceOutcome::Refused { reason });
    }
    let done =
        on_workspace(&chat, move |dir, _| workspace::permissions_remove(dir, &rule, group)).await;
    Ok(done.map_or_else(refused, WorkspaceOutcome::from))
}
