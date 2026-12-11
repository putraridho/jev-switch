//! The live Workspace adapter: the shared workspace code
//! (`jev_chat_io::workspace`), so Flashboard reads and writes the same files: `.mcp.json` and
//! the provider CLIs' own configs for MCP servers, the skills folders, and Claude's
//! `settings.local.json` for permission rules. Every call blocks; the screen makes them on the
//! background executor.
//!
//! Servers are listed unchecked the first time (checking runs every provider CLI and is slow);
//! a later read, "Reload" or Retry, checks them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use jev_chat_core::workspace as core;
use jev_chat_io::workspace as io;

use crate::application::workspace::{Change, Refused, WorkspaceEditor, WorkspaceSource};
use crate::domain::mcp::{AddTo, Provider, Server, Source, State, Transport};
use crate::domain::permissions::{Group as RuleGroup, Rule};
use crate::domain::skills::{front_matter, origin, Origin, Scope, Skill};
use crate::domain::workspace::{Catalog, Places};

/// How many lines of a `SKILL.md` the details show.
const TEXT_LINES: usize = 8;

/// Reads and changes Chat's folder through the chat service's own workspace module.
pub struct ChatWorkspace {
    /// Reads Chat's folder as it is now: Chat can change folder while the app runs.
    folder_of: Arc<dyn Fn() -> PathBuf + Send + Sync>,
    home: PathBuf,
    /// Whether jev-code's built-in orchestration server is listed (Chat's Orchestrate switch).
    orchestrate: bool,
    /// Set by the first read; later reads check the servers.
    read_once: AtomicBool,
}

impl ChatWorkspace {
    /// Over `folder` (Chat's folder), with the user's files under `home`.
    pub fn new(folder: PathBuf, home: PathBuf) -> Self {
        Self::following(Arc::new(move || folder.clone()), home)
    }

    /// Over the folder `folder_of` reads each time, with the user's files under `home`.
    pub fn following(folder_of: Arc<dyn Fn() -> PathBuf + Send + Sync>, home: PathBuf) -> Self {
        Self { folder_of, home, orchestrate: false, read_once: AtomicBool::new(false) }
    }

    /// Over the folder Flashboard runs in and the user's home.
    pub fn here() -> Self {
        let folder = std::env::current_dir().unwrap_or_default();
        Self::new(folder, home_dir())
    }

    /// Over the folder `folder_of` reads (Chat's), and the user's home.
    pub fn of_chat(folder_of: Arc<dyn Fn() -> PathBuf + Send + Sync>) -> Self {
        Self::following(folder_of, home_dir())
    }

    fn folder(&self) -> PathBuf {
        (self.folder_of)()
    }

    /// `path` as the files write it: `~/…` or absolute, else under the folder.
    fn expand(&self, path: &str) -> PathBuf {
        match path.strip_prefix("~/") {
            Some(rest) => self.home.join(rest),
            None if path == "~" => self.home.clone(),
            None => self.folder().join(path),
        }
    }

    fn mcp(&self) -> core::McpList {
        if self.read_once.swap(true, Ordering::Relaxed) {
            io::mcp_reload(&self.folder(), self.orchestrate)
        } else {
            io::mcp_list(&self.folder(), self.orchestrate, false)
        }
    }

    fn skills(&self) -> Vec<Skill> {
        io::skills_list(&self.folder()).skills.iter().map(|view| self.skill(view)).collect()
    }

    fn skill(&self, view: &core::SkillView) -> Skill {
        let file = self.expand(&view.path);
        let folder = if file.file_name().is_some_and(|n| n == "SKILL.md") { file.parent().map(Path::to_path_buf).unwrap_or_else(|| file.clone()) } else { file.clone() };
        let text = fs::read_to_string(folder.join("SKILL.md")).unwrap_or_default();
        let mut files: Vec<Arc<str>> =
            fs::read_dir(&folder).map(|entries| entries.filter_map(Result::ok).map(|e| Arc::from(e.file_name().to_string_lossy().as_ref())).collect()).unwrap_or_default();
        files.sort_by_key(|f| (&**f != "SKILL.md", f.clone()));
        let revision = fs::metadata(folder.join("SKILL.md"))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
        let shown_folder = view.path.strip_suffix("/SKILL.md").unwrap_or(&view.path);
        Skill {
            name: view.name.as_str().into(),
            scope: skill_scope(view),
            description: if view.description.is_empty() { front_matter(&text).unwrap_or_default().description } else { view.description.clone() }.into(),
            path: shown_folder.into(),
            on: view.enabled,
            files,
            text: text.lines().take(TEXT_LINES).collect::<Vec<_>>().join("\n").into(),
            revision,
        }
    }

    fn rules(&self) -> Vec<Rule> {
        io::permissions_list(&self.folder()).rules.iter().map(|view| self.rule(view)).collect()
    }

    fn rule(&self, view: &core::PermissionRuleView) -> Rule {
        let (text, group) = match view.group {
            core::PermissionGroup::Project => (view.rule.clone(), RuleGroup::Project),
            // An extra folder is listed as the read rule it grants, as the page words it.
            core::PermissionGroup::Folder => (format!("Read(/{}/**)", self.expand(&view.rule).display()), RuleGroup::Folders),
            core::PermissionGroup::User => (view.rule.clone(), RuleGroup::Yours),
        };
        Rule { text: text.into(), group, added: None }
    }

    /// The rule as the file keeps it and its list, for the rule listed as `text`.
    fn stored_rule(&self, text: &str) -> Option<(String, core::PermissionGroup)> {
        io::permissions_list(&self.folder()).rules.into_iter().find(|view| *self.rule(view).text == *text).map(|view| (view.rule, view.group))
    }
}

/// The server as the page shows it.
pub fn server(view: &core::McpServerView, checked: bool) -> Server {
    let source = match view.group {
        core::McpGroup::Project => Source::Project,
        core::McpGroup::BuiltIn => Source::BuiltIn,
        core::McpGroup::Global => view
            .removable_from
            .first()
            .copied()
            .or_else(|| view.presences.first().map(|p| p.scope))
            .and_then(|scope| provider_of(scope).map(Source::Provider))
            .unwrap_or(Source::Provider(Provider::Claude)),
    };
    let transport = match (view.group, view.transport) {
        (core::McpGroup::BuiltIn, _) => Transport::BuiltIn,
        (_, core::McpTransport::Http | core::McpTransport::Sse) => Transport::Http,
        (_, core::McpTransport::Stdio) => Transport::Command,
    };
    let state = match view.health {
        core::McpHealth::Connected => State::Connected,
        core::McpHealth::NeedsLogin => State::NeedsSignIn,
        core::McpHealth::NeedsApproval => State::Unknown("Claude starts it once you approve it".into()),
        core::McpHealth::Failed => State::Failed(view.reason.clone().unwrap_or_else(|| "it didn't start".to_owned()).into()),
        core::McpHealth::Disabled => State::Off("in its config".into()),
        core::McpHealth::NotChecked => State::Unknown(view.reason.clone().unwrap_or_else(|| "this provider doesn't report health".to_owned()).into()),
        core::McpHealth::Checking => State::Unknown("not checked yet. Press Reload".into()),
    };
    let mut used_by: Vec<&str> = Vec::new();
    for presence in &view.presences {
        for name in used_by_names(presence.scope) {
            if !used_by.contains(name) {
                used_by.push(name);
            }
        }
    }
    Server {
        name: view.name.as_str().into(),
        source,
        transport,
        target: view.target.as_str().into(),
        state,
        tool_count: view.tool_count.map_or(0, |n| usize::try_from(n).unwrap_or(0)),
        tools: Vec::new(),
        used_by: used_by.join(", ").into(),
        checked_mins: checked.then_some(0),
    }
}

/// The provider whose own config `scope` is.
fn provider_of(scope: core::McpScope) -> Option<Provider> {
    match scope {
        core::McpScope::Claude => Some(Provider::Claude),
        core::McpScope::Codex => Some(Provider::Codex),
        core::McpScope::Gemini => Some(Provider::Antigravity),
        core::McpScope::Project | core::McpScope::Orchestrate => None,
    }
}

/// The scope a server defined at `source` is removed from or signed in through.
fn scope_of(source: Source) -> Option<core::McpScope> {
    match source {
        Source::Project => Some(core::McpScope::Project),
        Source::Provider(Provider::Claude) => Some(core::McpScope::Claude),
        Source::Provider(Provider::Codex) => Some(core::McpScope::Codex),
        Source::Provider(Provider::Antigravity) => Some(core::McpScope::Gemini),
        Source::BuiltIn => None,
    }
}

/// Who uses a server configured under `scope`.
fn used_by_names(scope: core::McpScope) -> &'static [&'static str] {
    match scope {
        core::McpScope::Project => &["Claude", "Codex"],
        core::McpScope::Claude => &["Claude"],
        core::McpScope::Codex => &["Codex"],
        core::McpScope::Gemini => &["Antigravity"],
        core::McpScope::Orchestrate => &["jev-code"],
    }
}

fn skill_scope(view: &core::SkillView) -> Scope {
    match view.scope {
        core::SkillScope::Project => Scope::Project,
        core::SkillScope::User => Scope::You,
        core::SkillScope::Plugin => Scope::Plugin(view.plugin.clone().unwrap_or_default().into()),
    }
}

/// The user's home folder, or empty when the system names none.
fn home_dir() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default()
}

fn failed(why: String) -> Refused {
    Refused::Failed(why)
}

/// Where the text typed for a new skill points: a folder or file, or a git repository.
fn skill_source(text: &str) -> Result<core::SkillSource, Refused> {
    let text = text.trim().to_owned();
    match origin(&text) {
        Origin::Folder => Ok(core::SkillSource::Path { path: text }),
        Origin::Git => Ok(core::SkillSource::Git { url: text, skill: None }),
        Origin::GitTyping => Err(failed("Keep typing the repository's address.".to_owned())),
    }
}

impl WorkspaceSource for ChatWorkspace {
    fn places(&self) -> Places {
        Places { home: self.home.to_string_lossy().as_ref().into(), folder: self.folder().to_string_lossy().as_ref().into() }
    }

    fn load(&self) -> Result<Catalog, Refused> {
        let list = self.mcp();
        Ok(Catalog { servers: list.servers.iter().map(|view| server(view, list.checked)).collect(), skills: self.skills(), rules: self.rules() })
    }

    fn read_skill(&self, path: &str) -> Result<String, Refused> {
        let found = io::read_skill(&skill_source(path)?).map_err(failed)?;
        Ok(io::preview(&self.folder(), &found).body)
    }
}

impl WorkspaceEditor for ChatWorkspace {
    fn apply(&self, change: Change) -> Result<(), Refused> {
        match change {
            Change::AddServer(new) => {
                let AddTo::Project = new.to else {
                    return Err(failed("Flashboard adds servers to this project only for now. Add it in Claude or Codex and press Reload.".to_owned()));
                };
                let env = new.env.into_iter().map(|(key, value)| core::McpEnvVar { key, value }).collect();
                io::mcp_add(&self.folder(), self.orchestrate, &core::McpAddRequest { name: new.name, target: new.target, env }).map(|_| ()).map_err(failed)
            }
            Change::SignIn { name, source } => io::mcp_login(&self.folder(), self.orchestrate, &name, scope_of(source)).map_err(failed),
            Change::RemoveServer { name, source } => {
                let scope = scope_of(source).ok_or_else(|| failed("A built-in server can't be removed.".to_owned()))?;
                io::mcp_remove(&self.folder(), self.orchestrate, &name, Some(scope)).map(|_| ()).map_err(failed)
            }
            Change::AddSkill { from, name, to } => {
                let found = io::read_skill(&skill_source(&from)?).map_err(failed)?;
                let target = match to {
                    crate::domain::skills::AddTo::Project => core::SkillTarget::Project,
                    crate::domain::skills::AddTo::You => core::SkillTarget::User,
                };
                io::install(&self.folder(), &found, target, Some(&name)).map(|_| ()).map_err(failed)
            }
            Change::RemoveSkill(name) => io::skills_remove(&self.folder(), &name).map(|_| ()).map_err(failed),
            Change::SetSkill { name, on } => io::skills_set_enabled(&self.folder(), &name, on).map(|_| ()).map_err(failed),
            Change::AddRule(rule) => {
                let request = core::PermissionRequest::Rule { rule: rule.text.to_string() };
                io::permissions_add(&self.folder(), &request).map(|_| ()).map_err(failed)
            }
            Change::RemoveRule(text) => {
                let (rule, group) = self.stored_rule(&text).ok_or_else(|| failed("That rule is gone already.".to_owned()))?;
                io::permissions_remove(&self.folder(), &rule, group).map(|_| ()).map_err(failed)
            }
        }
    }

    fn check(&self, name: &str) -> Result<State, Refused> {
        let list = io::mcp_reload(&self.folder(), self.orchestrate);
        list.servers.iter().find(|view| view.name == name).map(|view| server(view, true).state).ok_or_else(|| failed(format!("`{name}` is not configured any more.")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(health: core::McpHealth, group: core::McpGroup) -> core::McpServerView {
        core::McpServerView {
            name: "github".into(),
            group,
            transport: core::McpTransport::Http,
            target: "https://x/mcp".into(),
            origin: core::McpOrigin::Config,
            health,
            reason: Some("connection refused".into()),
            presences: vec![
                core::McpPresence { scope: core::McpScope::Claude, health, reason: None },
                core::McpPresence { scope: core::McpScope::Codex, health, reason: None },
            ],
            login_scopes: Vec::new(),
            removable_from: vec![core::McpScope::Claude, core::McpScope::Codex],
            tool_count: Some(5),
        }
    }

    #[test]
    fn a_provider_server_keeps_its_first_config_and_every_user() {
        let s = server(&view(core::McpHealth::Connected, core::McpGroup::Global), true);
        assert_eq!(s.source, Source::Provider(Provider::Claude));
        assert_eq!(&*s.used_by, "Claude, Codex");
        assert_eq!((s.transport, s.state, s.tool_count, s.checked_mins), (Transport::Http, State::Connected, 5, Some(0)));
    }

    #[test]
    fn health_reads_as_the_page_words_it() {
        let state = |h| server(&view(h, core::McpGroup::Project), false).state;
        assert_eq!(state(core::McpHealth::NeedsLogin), State::NeedsSignIn);
        assert_eq!(state(core::McpHealth::Failed), State::Failed("connection refused".into()));
        assert_eq!(state(core::McpHealth::Disabled), State::Off("in its config".into()));
        assert!(matches!(state(core::McpHealth::Checking), State::Unknown(_)));
        assert_eq!(server(&view(core::McpHealth::Connected, core::McpGroup::Project), false).source, Source::Project);
        assert_eq!(server(&view(core::McpHealth::Connected, core::McpGroup::BuiltIn), false).transport, Transport::BuiltIn);
    }

    #[test]
    fn scopes_map_both_ways() {
        for source in [Source::Project, Source::Provider(Provider::Claude), Source::Provider(Provider::Codex), Source::Provider(Provider::Antigravity)] {
            let scope = scope_of(source).expect("has a scope");
            assert_eq!(provider_of(scope).map(Source::Provider).unwrap_or(Source::Project), source);
        }
        assert_eq!(scope_of(Source::BuiltIn), None);
    }

    #[test]
    fn reads_and_changes_a_real_folder() {
        let root = std::env::temp_dir().join(format!("fb-chatws-{}", std::process::id()));
        let folder = root.join("app");
        let home = root.join("home");
        fs::create_dir_all(folder.join(".claude")).expect("folder");
        fs::create_dir_all(&home).expect("home");
        let ws = ChatWorkspace::new(folder.clone(), home);
        let rule = Rule { text: "Bash(cargo test:*)".into(), group: RuleGroup::Project, added: None };
        assert_eq!(ws.apply(Change::AddRule(rule)), Ok(()));
        let loaded = ws.load().expect("loads");
        assert!(loaded.rules.iter().any(|r| &*r.text == "Bash(cargo test:*)" && r.group == RuleGroup::Project));
        assert_eq!(ws.apply(Change::RemoveRule("Bash(cargo test:*)".into())), Ok(()));
        assert!(ws.load().expect("loads").rules.iter().all(|r| &*r.text != "Bash(cargo test:*)"));
        assert!(matches!(ws.apply(Change::RemoveRule("Bash(nope)".into())), Err(Refused::Failed(_))));
        fs::remove_dir_all(&root).ok();
    }
}
