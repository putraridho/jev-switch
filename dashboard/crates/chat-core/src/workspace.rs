//! Typed IPC models for Settings › Workspace: the MCP servers, skills and permission rules the
//! agents in the chat's folder may use. The same configuration jev-code reads and changes.

use serde::{Deserialize, Serialize};

// ---------- MCP servers ----------

/// Where a server is configured.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum McpScope {
    /// The project's `.mcp.json`.
    Project,
    /// Claude Code's own configuration (`~/.claude.json`).
    Claude,
    /// Codex's `~/.codex/config.toml`.
    Codex,
    /// Antigravity / Gemini's `~/.gemini/config/mcp_config.json`.
    Gemini,
    /// jev-code's built-in worker delegation (on with Orchestrate).
    Orchestrate,
}

/// Which list group a server belongs to.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum McpGroup {
    /// "This project" (`.mcp.json`).
    Project,
    /// "From your providers": every project.
    Global,
    /// "Built in".
    BuiltIn,
}

/// How a server is reached.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum McpTransport {
    /// Streamable HTTP.
    Http,
    /// Server-sent events.
    Sse,
    /// A command run locally.
    Stdio,
}

/// How a provider sees a server.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum McpHealth {
    /// A check is running (or has not run: the list was read without one).
    Checking,
    /// The provider connected to it.
    Connected,
    /// It needs a sign-in (`mcp_login`).
    NeedsLogin,
    /// A project server Claude starts only once it is approved (`mcp_approve` with its name).
    NeedsApproval,
    /// The provider could not use it (`reason` says why).
    Failed,
    /// Switched off in the provider's config.
    Disabled,
    /// Nothing checks this provider's servers.
    NotChecked,
}

/// Who manages a server, which decides what can be done to it here.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum McpOrigin {
    /// A config file: removable here.
    Config,
    /// A Claude plugin: turned off with the plugin in Claude Code.
    Plugin,
    /// A claude.ai connector: signed in and removed on claude.ai.
    Connector,
}

/// One provider's view of a server.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct McpPresence {
    /// The provider config it is in.
    pub scope: McpScope,
    /// Its state there.
    pub health: McpHealth,
    /// Why it failed, in the provider's words.
    pub reason: Option<String>,
}

/// One MCP server, with every provider it is configured under.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct McpServerView {
    /// Its name.
    pub name: String,
    /// The list group (project, global or built in).
    pub group: McpGroup,
    /// How it is reached.
    pub transport: McpTransport,
    /// The URL or the command line.
    pub target: String,
    /// Who manages it.
    pub origin: McpOrigin,
    /// The state that needs the person most, across its providers.
    pub health: McpHealth,
    /// Why, when `health` is `failed`.
    pub reason: Option<String>,
    /// Each provider config it is in.
    pub presences: Vec<McpPresence>,
    /// The scopes `mcp_login` can sign in through (HTTP servers of Claude or Codex), the one
    /// that asks for a sign-in first.
    pub login_scopes: Vec<McpScope>,
    /// The scopes `mcp_remove` can take it out of (none for a plugin's or connector's server).
    pub removable_from: Vec<McpScope>,
    /// How many tools it offers, when a provider said; `None` when unknown (the provider
    /// CLIs do not report it today).
    pub tool_count: Option<u32>,
}

/// The MCP servers of the chat's folder.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct McpList {
    /// The folder they apply to.
    pub workspace: String,
    /// The project's `.mcp.json`, where `mcp_add` writes a server without keys.
    pub project_file: String,
    /// False while the project has servers no check may start yet: `mcp_approve` without a
    /// name approves them as the file stands.
    pub project_checkable: bool,
    /// The servers, in discovery order.
    pub servers: Vec<McpServerView>,
    /// True when the health above came from a check (false: read from the configs only).
    pub checked: bool,
}

/// One environment variable for a new local server.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct McpEnvVar {
    /// The name (`LINEAR_KEY`).
    pub key: String,
    /// The value.
    pub value: String,
}

/// What a pasted URL or command would add, for the Add form.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct McpTargetPreview {
    /// HTTP for a URL, stdio for a command.
    pub transport: McpTransport,
    /// A name filled in for the person (`linear`).
    pub suggested_name: String,
    /// "over http" or "runs locally (npx)".
    pub about: String,
    /// True when that name is already configured.
    pub name_taken: bool,
}

/// A server to add: to the project's `.mcp.json`, or, with environment values, to Claude's
/// local config for the folder so its keys are never written into the project.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct McpAddRequest {
    /// Letters, digits, `-` and `_`.
    pub name: String,
    /// A URL (`https://…`) or a command line.
    pub target: String,
    /// Environment for a local server (keys, tokens).
    pub env: Vec<McpEnvVar>,
}

// ---------- Skills ----------

/// Where a skill lives.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum SkillScope {
    /// This project (`.jev/skills`, `.claude/skills`).
    Project,
    /// The person's own, every project (`~/.config/jev-code/skills`).
    User,
    /// Brought by an installed extension: turned off, never removed.
    Plugin,
}

/// One skill.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct SkillView {
    /// The name it is called by.
    pub name: String,
    /// Its `description:`; empty when it has none.
    pub description: String,
    /// Where it lives.
    pub scope: SkillScope,
    /// The extension that brought it, for a plugin skill.
    pub plugin: Option<String>,
    /// False when turned off.
    pub enabled: bool,
    /// Its `SKILL.md`.
    pub path: String,
    /// What is wrong with it, when something is ("SKILL.md has no description…").
    pub problem: Option<String>,
}

/// The skills of the chat's folder.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct SkillList {
    /// The folder they apply to.
    pub workspace: String,
    /// The skills, project first.
    pub skills: Vec<SkillView>,
    /// Files that were skipped and why, one line each.
    pub problems: Vec<String>,
    /// Where `skills_add` writes for `project`.
    pub project_dir: String,
    /// Where `skills_add` writes for `user`; `None` without a home.
    pub user_dir: Option<String>,
}

/// Where a skill to add comes from.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SkillSource {
    /// A folder holding `SKILL.md`, or a `SKILL.md` file.
    Path {
        /// Absolute, or starting with `~/`.
        path: String,
    },
    /// A git repository; `skill` names one when it holds several.
    Git {
        /// `https://…`, `ssh://…` or `git@host:path`.
        url: String,
        /// The skill folder to take.
        skill: Option<String>,
    },
    /// A skill from the skills.sh registry (`skills_search`).
    Registry {
        /// `owner/repo`.
        source: String,
        /// The skill's id.
        skill_id: String,
    },
}

/// Where a new skill goes.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum SkillTarget {
    /// This project's `.jev/skills`.
    Project,
    /// The person's own skills folder.
    User,
}

/// A skill read from its source, shown before it is added.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct SkillPreview {
    /// The name it would get.
    pub name: String,
    /// Its `description:`.
    pub description: String,
    /// The start of its instructions (at most 1,200 characters).
    pub body: String,
    /// Files it brings.
    pub files: u32,
    /// Files left out (not text).
    pub skipped: u32,
    /// True when a skill of that name already exists.
    pub name_taken: bool,
}

/// One skill of the skills.sh registry.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct SkillRegistryEntry {
    /// The skill's id (its folder and name).
    pub skill_id: String,
    /// Its display name.
    pub name: String,
    /// `owner/repo`.
    pub source: String,
    /// How often it was installed.
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub installs: u64,
}

// ---------- Permissions ----------

/// Which list a rule is in.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum PermissionGroup {
    /// This project's allow rules (`.claude/settings.local.json`).
    Project,
    /// Extra folders the agents may read and edit (same file).
    Folder,
    /// The person's own rules for every project (`~/.claude/settings.json`), read only.
    User,
}

/// One allow rule or extra folder.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct PermissionRuleView {
    /// The rule (`Bash(cargo test:*)`) or the folder path.
    pub rule: String,
    /// Its list.
    pub group: PermissionGroup,
    /// The file it is in.
    pub source: String,
    /// False for the read-only user rules.
    pub editable: bool,
}

/// The permission rules of the chat's folder.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct PermissionList {
    /// The folder they apply to.
    pub workspace: String,
    /// The rules and folders, project first.
    pub rules: Vec<PermissionRuleView>,
    /// Files that could not be read, in words.
    pub problems: Vec<String>,
}

/// A rule to add, as the New rule form asks for it.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PermissionRequest {
    /// A shell command, with any arguments after it or exactly as typed.
    Command {
        /// The command (`npm test`).
        command: String,
        /// `Bash(npm test:*)` when true, `Bash(npm test)` when false.
        any_args: bool,
    },
    /// Edits anywhere in an absolute folder.
    EditsIn {
        /// The folder.
        folder: String,
    },
    /// Reading anywhere in an absolute folder.
    ReadsIn {
        /// The folder.
        folder: String,
    },
    /// A rule in Claude Code's syntax (also how Undo puts a removed rule back).
    Rule {
        /// The rule.
        rule: String,
    },
    /// An extra folder the agents may read and edit.
    Folder {
        /// Absolute, `~/…` or relative to the workspace; it must exist.
        path: String,
    },
}

/// The result of a removal: the list now, and what to pass to `permissions_add` to undo it.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct PermissionRemoved {
    /// The list after the removal.
    pub list: PermissionList,
    /// Puts the rule or folder back.
    pub undo: PermissionRequest,
}

/// A workspace change that failed, with the reason in words for the UI to show.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum WorkspaceOutcome<T> {
    /// It worked.
    Ok {
        /// The result.
        value: T,
    },
    /// It did not; nothing changed.
    Refused {
        /// Why, in a sentence ("`linear` is already in .mcp.json").
        reason: String,
    },
}

impl<T> From<Result<T, String>> for WorkspaceOutcome<T> {
    fn from(result: Result<T, String>) -> Self {
        match result {
            Ok(value) => Self::Ok { value },
            Err(reason) => Self::Refused { reason },
        }
    }
}
