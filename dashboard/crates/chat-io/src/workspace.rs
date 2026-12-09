//! Settings › Workspace: the MCP servers, skills and permission rules of the chat's folder.
//! Engine boundary: every rule lives in the engine crates (the code behind jev-code's `/mcp`,
//! `/skill` and `/permissions`); this file only maps it onto the IPC types. Blocking: the
//! commands call it on a blocking thread.

use jev_chat_core::workspace::{
    McpAddRequest, McpGroup, McpHealth, McpList, McpOrigin, McpPresence, McpScope, McpServerView,
    McpTargetPreview, McpTransport, PermissionGroup, PermissionList, PermissionRemoved,
    PermissionRequest, PermissionRuleView, SkillList, SkillPreview, SkillRegistryEntry,
    SkillScope, SkillSource, SkillTarget, SkillView,
};
use crate::engine_bridge::workspace as ws;
pub use ws::FoundSkill;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The longest an MCP check is waited for (each provider CLI has its own 45 s limit).
const CHECK_WAIT: Duration = Duration::from_secs(50);
/// The most characters of a skill's instructions a preview shows.
const PREVIEW_CHARS: usize = 1_200;

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

// ---------- MCP servers ----------

fn scope_of(scope: ws::McpScope) -> McpScope {
    match scope {
        ws::McpScope::Project => McpScope::Project,
        ws::McpScope::Claude => McpScope::Claude,
        ws::McpScope::Codex => McpScope::Codex,
        ws::McpScope::Gemini => McpScope::Gemini,
        ws::McpScope::Orchestrate => McpScope::Orchestrate,
    }
}

fn engine_scope(scope: McpScope) -> ws::McpScope {
    match scope {
        McpScope::Project => ws::McpScope::Project,
        McpScope::Claude => ws::McpScope::Claude,
        McpScope::Codex => ws::McpScope::Codex,
        McpScope::Gemini => ws::McpScope::Gemini,
        McpScope::Orchestrate => ws::McpScope::Orchestrate,
    }
}

fn transport_of(t: ws::McpTransport) -> McpTransport {
    match t {
        ws::McpTransport::Http => McpTransport::Http,
        ws::McpTransport::Sse => McpTransport::Sse,
        ws::McpTransport::Stdio => McpTransport::Stdio,
    }
}

fn origin_of(o: ws::McpOrigin) -> McpOrigin {
    match o {
        ws::McpOrigin::Config => McpOrigin::Config,
        ws::McpOrigin::Plugin => McpOrigin::Plugin,
        ws::McpOrigin::Connector => McpOrigin::Connector,
    }
}

fn health_of(h: &ws::McpHealth) -> (McpHealth, Option<String>) {
    match h {
        ws::McpHealth::NeedsApproval => (McpHealth::NeedsApproval, None),
        ws::McpHealth::Checking => (McpHealth::Checking, None),
        ws::McpHealth::Connected => (McpHealth::Connected, None),
        ws::McpHealth::NeedsLogin => (McpHealth::NeedsLogin, None),
        ws::McpHealth::Failed(why) => (McpHealth::Failed, Some(why.clone())),
        ws::McpHealth::Disabled => (McpHealth::Disabled, None),
        ws::McpHealth::Unknown => (McpHealth::NotChecked, None),
    }
}

fn server_view(server: &ws::McpServer) -> McpServerView {
    let scopes: Vec<ws::McpScope> = server.presences.iter().map(|p| p.scope).collect();
    let group = if scopes.contains(&ws::McpScope::Orchestrate) {
        McpGroup::BuiltIn
    } else if scopes.contains(&ws::McpScope::Project) {
        McpGroup::Project
    } else {
        McpGroup::Global
    };
    let (health, reason) = health_of(server.health());
    McpServerView {
        name: server.name.clone(),
        group,
        transport: transport_of(server.transport),
        target: server.target.clone(),
        origin: origin_of(server.origin),
        health,
        reason,
        presences: server
            .presences
            .iter()
            .map(|p| {
                let (health, reason) = health_of(&p.health);
                McpPresence {
                    scope: scope_of(p.scope),
                    health,
                    reason,
                }
            })
            .collect(),
        login_scopes: server.login_scopes().into_iter().map(scope_of).collect(),
        removable_from: server.removable_scopes().into_iter().map(scope_of).collect(),
        tool_count: None,
    }
}

fn servers(workspace: &Path, orchestrate: bool) -> Vec<ws::McpServer> {
    ws::mcp_group(&ws::mcp_discover(workspace, home().as_deref(), orchestrate))
}

/// Where the person's approvals are kept (their jev-code folder).
fn user_dir(workspace: &Path) -> Option<PathBuf> {
    ws::Places::from_env(workspace).user
}

/// Every server answer of the checks, waited for at most [`CHECK_WAIT`]; a server whose
/// check did not answer keeps `Checking`. A claude.ai connector Claude no longer lists is
/// left out.
fn checked(workspace: &Path, mut found: Vec<ws::McpServer>) -> Vec<ws::McpServer> {
    let answers = ws::mcp_check_in_background(&found, workspace);
    let began = Instant::now();
    while let Some(left) = CHECK_WAIT.checked_sub(began.elapsed()) {
        match answers.recv_timeout(left) {
            Ok((name, scope, health)) => {
                if let Some(server) = found.iter_mut().find(|s| s.name == name) {
                    server.set_health(scope, health);
                }
            }
            Err(_) => break,
        }
    }
    ws::mcp_without_unlisted_connectors(found)
}

/// The servers of `workspace`; with `check`, asked of the provider CLIs (slow: Claude connects
/// to each), else read from the configs with their health still `checking`.
pub fn mcp_list(workspace: &Path, orchestrate: bool, check: bool) -> McpList {
    mcp_list_in(workspace, orchestrate, check, user_dir(workspace).as_deref())
}

fn mcp_list_in(workspace: &Path, orchestrate: bool, check: bool, user: Option<&Path>) -> McpList {
    let mut found = servers(workspace, orchestrate);
    if check {
        found = checked(workspace, found);
    }
    let has_project = found.iter().any(|s| s.presences.iter().any(|p| p.scope == ws::McpScope::Project));
    McpList {
        workspace: shown(workspace),
        project_file: shown(&ws::mcp_project_file::path(workspace)),
        project_checkable: !has_project || user.is_some_and(|u| ws::mcp_project_trusted_by(u, workspace)),
        servers: found.iter().map(server_view).collect(),
        checked: check,
    }
}

/// Forgets the kept health answers (of one server or all: the CLIs answer for all at once)
/// and checks again.
pub fn mcp_reload(workspace: &Path, orchestrate: bool) -> McpList {
    ws::mcp_forget_checks();
    mcp_list(workspace, orchestrate, true)
}

/// What a pasted URL or command would add.
pub fn mcp_preview(
    workspace: &Path,
    orchestrate: bool,
    target: &str,
) -> Result<McpTargetPreview, String> {
    let spec = ws::McpSpec::parse(target, Vec::new()).ok_or("paste a URL or a command")?;
    let suggested_name = spec.suggested_name();
    let name_taken = servers(workspace, orchestrate)
        .iter()
        .any(|s| s.name == suggested_name);
    Ok(McpTargetPreview {
        transport: match spec {
            ws::McpSpec::Http { .. } => McpTransport::Http,
            ws::McpSpec::Stdio { .. } => McpTransport::Stdio,
        },
        suggested_name,
        about: spec.about(),
        name_taken,
    })
}

/// Adds a server (to the project's `.mcp.json`, or with keys to Claude's local config); a name
/// already configured anywhere is refused.
pub fn mcp_add(workspace: &Path, orchestrate: bool, req: &McpAddRequest) -> Result<McpList, String> {
    mcp_add_in(workspace, orchestrate, req, user_dir(workspace).as_deref())
}

fn mcp_add_in(workspace: &Path, orchestrate: bool, req: &McpAddRequest, user: Option<&Path>) -> Result<McpList, String> {
    let env = req
        .env
        .iter()
        .filter(|v| !v.key.trim().is_empty())
        .map(|v| {
            let key = v.key.trim();
            let ok = key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if ok {
                Ok((key.to_owned(), v.value.clone()))
            } else {
                Err(format!("`{key}` is not an environment variable name"))
            }
        })
        .collect::<Result<Vec<_>, String>>()?;
    let spec = ws::McpSpec::parse(&req.target, env).ok_or("paste a URL or a command")?;
    let name = req.name.trim();
    if servers(workspace, orchestrate).iter().any(|s| s.name == name) {
        return Err(format!("a server named `{name}` is already configured"));
    }
    ws::mcp_provider_cli::add_in(workspace, name, &spec, user, |cmd| {
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
    })?;
    ws::mcp_forget_checks();
    Ok(mcp_list_in(workspace, orchestrate, false, user))
}

/// Approves: with a name, that project server for Claude (which then starts it); without,
/// checking the project's servers as `.mcp.json` stands now (their commands start).
pub fn mcp_approve(workspace: &Path, orchestrate: bool, name: Option<&str>) -> Result<McpList, String> {
    mcp_approve_in(workspace, orchestrate, name, user_dir(workspace).as_deref())
}

fn mcp_approve_in(workspace: &Path, orchestrate: bool, name: Option<&str>, user: Option<&Path>) -> Result<McpList, String> {
    if let Some(name) = name {
        if !ws::mcp_project_file::names(workspace).iter().any(|n| n == name) {
            return Err(format!("`{name}` is not in this project's .mcp.json"));
        }
        ws::mcp_claude_approval::approve(workspace, name)?;
    } else {
        let user = user.ok_or("no user folder to keep the approval in")?;
        ws::mcp_approve_project_servers_by(user, workspace)?;
    }
    ws::mcp_forget_checks();
    Ok(mcp_list_in(workspace, orchestrate, false, user))
}

/// Removes a server from `scope` (or from the one place it is configured). A server in several
/// places needs the scope.
pub fn mcp_remove(
    workspace: &Path,
    orchestrate: bool,
    name: &str,
    scope: Option<McpScope>,
) -> Result<McpList, String> {
    let found = servers(workspace, orchestrate);
    let server = found
        .iter()
        .find(|s| s.name == name)
        .ok_or_else(|| format!("`{name}` is not configured"))?;
    let scope = match scope {
        Some(scope) => engine_scope(scope),
        None => match server.presences.as_slice() {
            [only] => only.scope,
            _ => return Err(format!("`{name}` is configured in several places: say which")),
        },
    };
    if !server.presences.iter().any(|p| p.scope == scope) {
        return Err(format!("`{name}` is not configured under {scope}"));
    }
    ws::mcp_provider_cli::remove(workspace, name, scope, |cmd| {
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
    })?;
    ws::mcp_forget_checks();
    Ok(mcp_list(workspace, orchestrate, false))
}

/// Starts `<provider> mcp login <server>` (it opens the browser) and returns at once; the UI
/// then waits for the person and checks again with [`mcp_reload`].
pub fn mcp_login(
    workspace: &Path,
    orchestrate: bool,
    name: &str,
    scope: Option<McpScope>,
) -> Result<(), String> {
    let found = servers(workspace, orchestrate);
    let server = found
        .iter()
        .find(|s| s.name == name)
        .ok_or_else(|| format!("`{name}` is not configured"))?;
    let scopes = server.login_scopes();
    let scope = match scope {
        Some(s) if scopes.contains(&engine_scope(s)) => engine_scope(s),
        Some(_) => return Err(format!("`{name}` has no sign-in there")),
        None => *scopes
            .first()
            .ok_or("only HTTP servers configured for Claude or Codex can sign in")?,
    };
    let mut cmd = ws::mcp_provider_cli::login_command(scope, name)?;
    let mut child = cmd
        .current_dir(workspace)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start the sign-in: {e}"))?;
    let stderr = child.stderr.take();
    let (done, ended) = std::sync::mpsc::channel();
    // Reaped when the person finishes; the health is forgotten so the next check asks.
    std::thread::spawn(move || {
        let mut said = String::new();
        if let Some(mut pipe) = stderr {
            let _ = std::io::Read::read_to_string(&mut pipe, &mut said);
        }
        let status = child.wait();
        ws::mcp_forget_checks();
        let _ = done.send((status, said));
    });
    // A sign-in that cannot start (unknown server, no browser, CLI error) ends at once: say why
    // instead of telling the person to finish in a browser that never opened.
    match ended.recv_timeout(LOGIN_FAILS_WITHIN) {
        Ok((Ok(status), said)) if !status.success() => {
            let why = said.trim().lines().last().unwrap_or("").to_string();
            Err(if why.is_empty() { format!("the sign-in ended ({status})") } else { format!("the sign-in failed: {why}") })
        }
        Ok((Err(e), _)) => Err(format!("the sign-in failed: {e}")),
        _ => Ok(()),
    }
}

/// How long a sign-in is watched for an immediate failure before the browser is left to it.
const LOGIN_FAILS_WITHIN: Duration = Duration::from_secs(3);

// ---------- Skills ----------

fn places(workspace: &Path) -> ws::Places {
    ws::Places::from_env(workspace)
}

fn skill_view(entry: &ws::LibraryEntry, enabled: bool) -> SkillView {
    let (scope, plugin) = match &entry.origin {
        ws::LibraryOrigin::Project => (SkillScope::Project, None),
        ws::LibraryOrigin::User => (SkillScope::User, None),
        ws::LibraryOrigin::Extension(name) => (SkillScope::Plugin, Some(name.clone())),
    };
    let problem = entry.meta.description.trim().is_empty().then(|| {
        String::from("SKILL.md has no description, so models can't tell when to use it")
    });
    SkillView {
        name: entry.name.clone(),
        description: entry.meta.description.clone(),
        scope,
        plugin,
        enabled,
        path: shown(&entry.path),
        problem,
    }
}

/// The skills of `workspace`, the turned-off ones with them.
pub fn skills_list(workspace: &Path) -> SkillList {
    let places = places(workspace);
    let lib = ws::Library::discover(&places, &[]);
    let mut skills: Vec<SkillView> = lib
        .of_kind(ws::LibraryKind::Skill)
        .map(|e| skill_view(e, true))
        .chain(lib.disabled.iter().map(|e| skill_view(e, false)))
        .collect();
    let rank = |s: &SkillView| match s.scope {
        SkillScope::Project => 0,
        SkillScope::User => 1,
        SkillScope::Plugin => 2,
    };
    skills.sort_by(|a, b| (rank(a), &a.name).cmp(&(rank(b), &b.name)));
    SkillList {
        workspace: shown(workspace),
        skills,
        problems: lib
            .problems
            .into_iter()
            .filter(|p| p.contains("SKILL.md") || p.contains("/skills/"))
            .collect(),
        project_dir: ws::skills_dir(&places, ws::SkillTarget::Project)
            .map(|d| shown(&d))
            .unwrap_or_default(),
        user_dir: ws::skills_dir(&places, ws::SkillTarget::User).map(|d| shown(&d)),
    }
}

/// `~/x` against the home folder; anything else as it is.
fn expand_home(path: &str) -> PathBuf {
    let path = path.trim();
    match (path.strip_prefix("~/"), home()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(path),
    }
}

/// Reads a skill from a folder, file or git URL (the registry needs the network: see
/// [`registry_skill`]).
pub fn read_skill(source: &SkillSource) -> Result<ws::FoundSkill, String> {
    match source {
        SkillSource::Path { path } => {
            let path = expand_home(path);
            if !path.is_absolute() {
                return Err(String::from("give the full path of the folder or SKILL.md"));
            }
            ws::skill_source::read_path(&path)
        }
        SkillSource::Git { url, skill } => {
            let scratch = scratch_dir()?;
            let found = ws::skill_source::read_git(url, skill.as_deref(), &scratch);
            let _ = std::fs::remove_dir_all(&scratch);
            found
        }
        SkillSource::Registry { .. } => Err(String::from("a registry skill is read over the network")),
    }
}

/// A private, empty folder for a clone.
fn scratch_dir() -> Result<PathBuf, String> {
    let base = crate::engine_bridge::state_dir().ok_or("there is no state folder")?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = base.join("skill-clones").join(format!("{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// A skills.sh skill's files, read from GitHub.
pub async fn registry_skill(source: &str, skill_id: &str) -> Result<ws::FoundSkill, String> {
    let client = ws::skills_registry::client();
    let skill = ws::skills_registry::Skill {
        skill_id: skill_id.to_owned(),
        name: String::new(),
        source: source.to_owned(),
        installs: 0,
    };
    let files = ws::skills_registry::fetch_skill_files(&client, &skill).await?;
    let files = files.into_iter().map(|f| (f.path, f.contents)).collect();
    let name = ws::skill_source::name_from(skill_id).ok_or("the skill's id is not a usable name")?;
    ws::skill_source::from_files(name, files, 0)
}

/// What adding `found` would bring.
pub fn preview(workspace: &Path, found: &ws::FoundSkill) -> SkillPreview {
    let list = skills_list(workspace);
    let mut body: String = found.body.chars().take(PREVIEW_CHARS).collect();
    if found.body.chars().count() > PREVIEW_CHARS {
        body.push('…');
    }
    SkillPreview {
        name: found.name.clone(),
        description: found.description.clone(),
        body,
        files: u32::try_from(found.files.len()).unwrap_or(u32::MAX),
        skipped: u32::try_from(found.skipped).unwrap_or(u32::MAX),
        name_taken: list.skills.iter().any(|s| s.name == found.name),
    }
}

/// Installs `found` under `name` (its own when `None`) for `target`.
pub fn install(
    workspace: &Path,
    found: &ws::FoundSkill,
    target: SkillTarget,
    name: Option<&str>,
) -> Result<SkillList, String> {
    let places = places(workspace);
    let target = match target {
        SkillTarget::Project => ws::SkillTarget::Project,
        SkillTarget::User => ws::SkillTarget::User,
    };
    let dir = ws::skills_dir(&places, target).ok_or("there is no home folder for your own skills")?;
    let name = name.map_or(found.name.as_str(), str::trim);
    if skills_list(workspace).skills.iter().any(|s| s.name == name) {
        return Err(format!("a skill named `{name}` already exists"));
    }
    ws::install_skill_files_in(&dir, name, &found.files)?;
    Ok(skills_list(workspace))
}

/// Deletes a project or user skill (a plugin skill is turned off instead).
pub fn skills_remove(workspace: &Path, name: &str) -> Result<SkillList, String> {
    let places = places(workspace);
    let lib = ws::Library::discover(&places, &[]);
    let entry = lib
        .of_kind(ws::LibraryKind::Skill)
        .chain(lib.disabled.iter())
        .find(|e| e.name == name)
        .ok_or_else(|| format!("there is no skill named `{name}`"))?;
    ws::remove_skill(&places, entry)?;
    // A removed skill is not remembered as turned off.
    let _ = ws::set_skill_enabled(&places, name, true);
    Ok(skills_list(workspace))
}

/// Turns a skill on or off for every project (jev-code honours it too).
pub fn skills_set_enabled(workspace: &Path, name: &str, on: bool) -> Result<SkillList, String> {
    let list = skills_list(workspace);
    if !list.skills.iter().any(|s| s.name == name) {
        return Err(format!("there is no skill named `{name}`"));
    }
    ws::set_skill_enabled(&places(workspace), name, on)?;
    Ok(skills_list(workspace))
}

/// The skills.sh registry: matches for `query`, or the most installed without one.
pub async fn skills_search(query: Option<&str>) -> Result<Vec<SkillRegistryEntry>, String> {
    if !ws::skills_registry::browsing_enabled() {
        return Err(String::from("the skills.sh registry is switched off (JEV_SKILLS_REGISTRY=off)"));
    }
    let client = ws::skills_registry::client();
    let found = match query.map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => ws::skills_registry::fetch_search(&client, q).await?,
        None => ws::skills_registry::fetch_popular(&client).await?,
    };
    Ok(found
        .into_iter()
        .map(|s| SkillRegistryEntry {
            name: if s.name.is_empty() { s.skill_id.clone() } else { s.name },
            skill_id: s.skill_id,
            source: s.source,
            installs: s.installs,
        })
        .collect())
}

// ---------- Permissions ----------

/// The permission rules of `workspace`.
pub fn permissions_list(workspace: &Path) -> PermissionList {
    let listing = ws::permission_listing(workspace, home().as_deref());
    let local = shown(&listing.local_path);
    let user = listing.user_path.as_deref().map(shown).unwrap_or_default();
    let view = |rule: &String, group: PermissionGroup, source: &str| PermissionRuleView {
        rule: rule.clone(),
        group,
        source: source.to_owned(),
        editable: group != PermissionGroup::User,
    };
    let rules = listing
        .allow
        .iter()
        .map(|r| view(r, PermissionGroup::Project, &local))
        .chain(listing.directories.iter().map(|d| view(d, PermissionGroup::Folder, &local)))
        .chain(listing.user_allow.iter().map(|r| view(r, PermissionGroup::User, &user)))
        .collect();
    PermissionList {
        workspace: shown(workspace),
        rules,
        problems: listing.problems,
    }
}

fn rule_request(req: &PermissionRequest) -> Option<ws::RuleRequest> {
    Some(match req {
        PermissionRequest::Command { command, any_args } => ws::RuleRequest::Command {
            command: command.clone(),
            any_args: *any_args,
        },
        PermissionRequest::EditsIn { folder } => ws::RuleRequest::EditsIn(shown(&expand_home(folder))),
        PermissionRequest::ReadsIn { folder } => ws::RuleRequest::ReadsIn(shown(&expand_home(folder))),
        PermissionRequest::Rule { rule } => ws::RuleRequest::Typed(rule.clone()),
        PermissionRequest::Folder { .. } => return None,
    })
}

/// What the request would be saved as ("Saved as Bash(npm test:*)"), checked.
pub fn permissions_preview(workspace: &Path, req: &PermissionRequest) -> Result<String, String> {
    match req {
        PermissionRequest::Folder { path } => {
            ws::resolve_dir(path, workspace, home().as_deref()).map(|p| shown(&p))
        }
        other => rule_request(other).map_or_else(
            || Err(String::from("not a rule")),
            |r| ws::compose_rule(&r),
        ),
    }
}

/// Adds a rule or an extra folder to the project's `.claude/settings.local.json`. One that is
/// already there is fine.
pub fn permissions_add(workspace: &Path, req: &PermissionRequest) -> Result<PermissionList, String> {
    match req {
        PermissionRequest::Folder { path } => {
            let dir = ws::resolve_dir(path, workspace, home().as_deref())?;
            ws::add_directory(workspace, &dir).map_err(|e| e.to_string())?;
        }
        other => {
            let rule = permissions_preview(workspace, other)?;
            ws::add_allow_rule(workspace, &rule).map_err(|e| e.to_string())?;
        }
    }
    Ok(permissions_list(workspace))
}

/// Removes a project rule or extra folder; the answer says how to put it back (Undo).
pub fn permissions_remove(
    workspace: &Path,
    rule: &str,
    group: PermissionGroup,
) -> Result<PermissionRemoved, String> {
    let (removed, undo) = match group {
        PermissionGroup::Project => (
            ws::remove_allow_rule(workspace, rule).map_err(|e| e.to_string())?,
            PermissionRequest::Rule {
                rule: rule.to_owned(),
            },
        ),
        PermissionGroup::Folder => (
            ws::remove_directory(workspace, rule).map_err(|e| e.to_string())?,
            PermissionRequest::Folder {
                path: rule.to_owned(),
            },
        ),
        PermissionGroup::User => {
            return Err(String::from(
                "your own rules for every project are read only here: edit ~/.claude/settings.json",
            ))
        }
    };
    if !removed {
        return Err(format!("{rule} is not in this project's rules"));
    }
    Ok(PermissionRemoved {
        list: permissions_list(workspace),
        undo,
    })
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
    use jev_chat_core::workspace::McpEnvVar;

    #[test]
    fn mcp_servers_are_added_listed_and_removed_in_the_project_file() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path();
        let name = format!("jev-test-{}", std::process::id());
        let target = format!("npx -y @{name}/mcp-server");
        let preview = mcp_preview(ws, false, &target).unwrap();
        assert_eq!(preview.suggested_name, name);
        assert_eq!(preview.transport, McpTransport::Stdio);
        assert!(!preview.name_taken);
        let req = McpAddRequest {
            name: name.clone(),
            target: target.clone(),
            env: vec![McpEnvVar {
                key: "LINEAR_KEY".into(),
                value: "k".into(),
            }],
        };
        let user = ws.join("user");
        let req = McpAddRequest { env: Vec::new(), ..req };
        let list = mcp_add_in(ws, true, &req, Some(&user)).unwrap();
        assert!(list.project_checkable, "the folder's first server makes it checkable");
        let server = list.servers.iter().find(|s| s.name == name).unwrap();
        assert_eq!(server.group, McpGroup::Project);
        assert_eq!(server.removable_from, [McpScope::Project]);
        assert!(server.login_scopes.is_empty(), "a local server has no sign-in");
        let builtin = list.servers.iter().find(|s| s.name == "jev").unwrap();
        assert_eq!(builtin.group, McpGroup::BuiltIn);
        assert!(mcp_add_in(ws, false, &req, Some(&user)).unwrap_err().contains("already"));
        let bad_env = McpAddRequest {
            name: "x".into(),
            env: vec![McpEnvVar {
                key: "A B".into(),
                value: String::new(),
            }],
            ..req.clone()
        };
        assert!(mcp_add_in(ws, false, &bad_env, Some(&user)).is_err());
        assert!(mcp_preview(ws, false, &target).unwrap().name_taken);
        assert!(mcp_login(ws, false, &name, None).is_err());
        let list = mcp_remove(ws, false, &name, None).unwrap();
        assert!(list.servers.iter().all(|s| s.name != name));
        assert!(mcp_remove(ws, false, &name, None).is_err());
    }

    #[test]
    fn someone_elses_project_servers_wait_for_approval_before_a_check_starts_them() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path();
        let user = ws.join("user");
        std::fs::write(ws.join(".mcp.json"), r#"{"mcpServers":{"theirs":{"command":"run-me"}}}"#).unwrap();
        assert!(!mcp_list_in(ws, false, false, Some(&user)).project_checkable);
        let list = mcp_approve_in(ws, false, None, Some(&user)).unwrap();
        assert!(list.project_checkable, "approved as the file stands");
        mcp_approve_in(ws, false, Some("theirs"), Some(&user)).unwrap();
        let settings = std::fs::read_to_string(ws.join(".claude/settings.local.json")).unwrap();
        assert!(settings.contains("theirs"), "{settings}");
        assert!(mcp_approve_in(ws, false, Some("nope"), Some(&user)).is_err());
    }

    #[test]
    fn permission_rules_are_added_removed_and_put_back() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path();
        let req = PermissionRequest::Command {
            command: "npm test".into(),
            any_args: true,
        };
        assert_eq!(permissions_preview(ws, &req).unwrap(), "Bash(npm test:*)");
        let list = permissions_add(ws, &req).unwrap();
        let rule = &list.rules[0];
        assert_eq!(
            (rule.rule.as_str(), rule.group, rule.editable),
            ("Bash(npm test:*)", PermissionGroup::Project, true)
        );
        assert!(rule.source.ends_with("settings.local.json"));
        assert!(permissions_add(
            ws,
            &PermissionRequest::Rule {
                rule: "everything".into()
            }
        )
        .is_err());
        let removed = permissions_remove(ws, "Bash(npm test:*)", PermissionGroup::Project).unwrap();
        assert!(removed.list.rules.iter().all(|r| r.group != PermissionGroup::Project));
        let back = permissions_add(ws, &removed.undo).unwrap();
        assert_eq!(back.rules[0].rule, "Bash(npm test:*)");
        assert!(permissions_remove(ws, "Bash(x)", PermissionGroup::Project).is_err());
        assert!(permissions_remove(ws, "Bash(ls:*)", PermissionGroup::User).is_err());
        let extra = ws.join("notes");
        std::fs::create_dir(&extra).unwrap();
        let list = permissions_add(
            ws,
            &PermissionRequest::Folder {
                path: "notes".into(),
            },
        )
        .unwrap();
        assert!(list.rules.iter().any(|r| r.group == PermissionGroup::Folder));
    }

    #[test]
    fn a_skill_from_a_folder_is_previewed_added_turned_off_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("proj");
        std::fs::create_dir(&ws).unwrap();
        let src = dir.path().join("strict-review");
        std::fs::create_dir(&src).unwrap();
        std::fs::write(
            src.join("SKILL.md"),
            "---\ndescription: Review hard\n---\nRead every file.",
        )
        .unwrap();
        let source = SkillSource::Path {
            path: shown(&src),
        };
        let found = read_skill(&source).unwrap();
        let shown_first = preview(&ws, &found);
        assert_eq!(
            (shown_first.name.as_str(), shown_first.files, shown_first.name_taken),
            ("strict-review", 1, false)
        );
        let list = install(&ws, &found, SkillTarget::Project, None).unwrap();
        let skill = list.skills.iter().find(|s| s.name == "strict-review").unwrap();
        assert_eq!((skill.scope, skill.enabled), (SkillScope::Project, true));
        assert!(install(&ws, &found, SkillTarget::Project, None).is_err());
        assert!(read_skill(&SkillSource::Path {
            path: "relative".into()
        })
        .is_err());
        let list = skills_remove(&ws, "strict-review").unwrap();
        assert!(list.skills.iter().all(|s| s.name != "strict-review"));
    }
}
