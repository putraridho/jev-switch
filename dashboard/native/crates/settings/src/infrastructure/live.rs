//! The live Workspace reader: Chat's folder's `.mcp.json`, Claude's and Antigravity's MCP
//! configs, the skills folders, and the permission rules of Claude's settings files. It only
//! reads: every change is refused with [`Refused::ReadOnly`] (writing these files safely is a
//! later step), and servers are listed as not checked, since starting them is the chat
//! service's job. Codex's TOML config is not read yet. Every call blocks; the screen makes them
//! on the background executor.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use serde::Deserialize;

use crate::application::workspace::{Change, Refused, WorkspaceEditor, WorkspaceSource};
use crate::domain::mcp::{Provider, Server, Source, State, Transport};
use crate::domain::permissions::{Group as RuleGroup, Rule};
use crate::domain::skills::{front_matter, Scope, Skill};
use crate::domain::workspace::{Catalog, Places};

/// How many lines of a `SKILL.md` the details show.
const TEXT_LINES: usize = 8;

/// Reads Chat's folder and the user's configs from disk.
pub struct LiveWorkspace {
    home: PathBuf,
    folder: PathBuf,
}

impl LiveWorkspace {
    /// A reader of `folder` (Chat's folder), with the user's configs under `home`.
    pub fn new(folder: PathBuf, home: PathBuf) -> Self {
        Self { home, folder }
    }

    /// A reader of the folder Flashboard runs in, with the configs under the user's home.
    pub fn here() -> Self {
        let folder = std::env::current_dir().unwrap_or_default();
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
        Self::new(folder, home)
    }

    fn expand(&self, path: &str) -> PathBuf {
        match path.strip_prefix("~/") {
            Some(rest) => self.home.join(rest),
            None if path == "~" => self.home.clone(),
            None => self.folder.join(path),
        }
    }
}

/// An MCP config's servers (`.mcp.json`, Antigravity's settings).
#[derive(Default, Deserialize)]
struct McpFile {
    #[serde(default, rename = "mcpServers")]
    servers: BTreeMap<String, McpEntry>,
}

/// One server as the configs write it.
#[derive(Default, Deserialize)]
struct McpEntry {
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default, rename = "httpUrl")]
    http_url: Option<String>,
    #[serde(default)]
    disabled: bool,
}

/// `~/.claude.json`: the user's servers, and each project's.
#[derive(Default, Deserialize)]
struct ClaudeJson {
    #[serde(default, rename = "mcpServers")]
    servers: BTreeMap<String, McpEntry>,
    #[serde(default)]
    projects: BTreeMap<String, McpFile>,
}

/// A Claude settings file's permissions.
#[derive(Default, Deserialize)]
struct SettingsFile {
    #[serde(default)]
    permissions: Permissions,
}

#[derive(Default, Deserialize)]
struct Permissions {
    #[serde(default)]
    allow: Vec<String>,
    #[serde(default, rename = "additionalDirectories")]
    folders: Vec<String>,
}

/// The JSON file at `path`; its default when it is missing.
fn json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> Result<T, Refused> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| Refused::Failed(format!("Couldn't read {}: {e}", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(Refused::Failed(format!("Couldn't read {}: {e}", path.display()))),
    }
}

const NOT_CHECKED: &str = "Flashboard doesn't start servers to check them yet";

fn server(name: String, entry: McpEntry, source: Source, used_by: &str) -> Server {
    let (transport, target) = match (entry.url.or(entry.http_url), entry.command) {
        (Some(url), _) => (Transport::Http, url),
        (None, Some(command)) => (Transport::Command, std::iter::once(command).chain(entry.args).collect::<Vec<_>>().join(" ")),
        (None, None) => (Transport::Command, String::new()),
    };
    let state = if entry.disabled { State::Off("in its config".into()) } else { State::Unknown(NOT_CHECKED.into()) };
    Server { name: name.into(), source, transport, target: target.into(), state, tool_count: 0, tools: Vec::new(), used_by: used_by.into(), checked_mins: None }
}

impl LiveWorkspace {
    fn servers(&self) -> Result<Vec<Server>, Refused> {
        let mut out = Vec::new();
        let project: McpFile = json(&self.folder.join(".mcp.json"))?;
        out.extend(project.servers.into_iter().map(|(n, e)| server(n, e, Source::Project, "Claude, Codex")));
        let claude: ClaudeJson = json(&self.home.join(".claude.json"))?;
        let mut claude_servers = claude.servers;
        if let Some(here) = claude.projects.into_iter().find(|(path, _)| Path::new(path) == self.folder) {
            claude_servers.extend(here.1.servers);
        }
        out.extend(claude_servers.into_iter().map(|(n, e)| server(n, e, Source::Provider(Provider::Claude), "Claude")));
        let gemini: McpFile = json(&self.home.join(".gemini/settings.json"))?;
        out.extend(gemini.servers.into_iter().map(|(n, e)| server(n, e, Source::Provider(Provider::Antigravity), "Antigravity")));
        Ok(out)
    }

    fn skills(&self) -> Vec<Skill> {
        let folders: [(PathBuf, &str, Scope); 4] = [
            (self.folder.join(".jev/skills"), ".jev/skills", Scope::Project),
            (self.folder.join(".claude/skills"), ".claude/skills", Scope::Project),
            (self.home.join(".config/jev-code/skills"), "~/.config/jev-code/skills", Scope::You),
            (self.home.join(".claude/skills"), "~/.claude/skills", Scope::You),
        ];
        let mut out = Vec::new();
        for (dir, shown, scope) in folders {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            let mut found: Vec<_> = entries.filter_map(Result::ok).filter(|e| e.path().join("SKILL.md").is_file()).collect();
            found.sort_by_key(|e| e.file_name());
            for entry in found {
                let folder = entry.path();
                let file = folder.join("SKILL.md");
                let Ok(text) = fs::read_to_string(&file) else { continue };
                let dir_name = entry.file_name().to_string_lossy().into_owned();
                let front = front_matter(&text).unwrap_or_default();
                let name = if front.name.is_empty() { dir_name.clone() } else { front.name };
                let mut files: Vec<Arc<str>> = fs::read_dir(&folder).map(|it| it.filter_map(Result::ok).map(|e| Arc::from(e.file_name().to_string_lossy().as_ref())).collect()).unwrap_or_default();
                files.sort_by_key(|f| (&**f != "SKILL.md", f.clone()));
                let revision = fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
                let start: Vec<&str> = text.lines().take(TEXT_LINES).collect();
                out.push(Skill {
                    name: name.into(),
                    scope: scope.clone(),
                    description: front.description.into(),
                    path: format!("{shown}/{dir_name}").into(),
                    on: true,
                    files,
                    text: start.join("\n").into(),
                    revision,
                });
            }
        }
        out
    }

    fn rules(&self) -> Result<Vec<Rule>, Refused> {
        let mut out = Vec::new();
        let folder = self.folder.to_string_lossy().into_owned();
        for name in ["settings.local.json", "settings.json"] {
            let file: SettingsFile = json(&self.folder.join(".claude").join(name))?;
            for text in file.permissions.allow {
                let outside = text.starts_with("Read(//") && !text.contains(&folder);
                out.push(Rule { text: text.into(), group: if outside { RuleGroup::Folders } else { RuleGroup::Project }, added: None });
            }
            for dir in file.permissions.folders {
                out.push(Rule { text: format!("Read(/{}/**)", self.expand(&dir).display()).into(), group: RuleGroup::Folders, added: None });
            }
        }
        let yours: SettingsFile = json(&self.home.join(".claude/settings.json"))?;
        out.extend(yours.permissions.allow.into_iter().map(|text| Rule { text: text.into(), group: RuleGroup::Yours, added: None }));
        out.dedup_by(|a, b| a.text == b.text && a.group == b.group);
        Ok(out)
    }
}

impl WorkspaceSource for LiveWorkspace {
    fn places(&self) -> Places {
        Places { home: self.home.to_string_lossy().as_ref().into(), folder: self.folder.to_string_lossy().as_ref().into() }
    }

    fn load(&self) -> Result<Catalog, Refused> {
        Ok(Catalog { servers: self.servers()?, skills: self.skills(), rules: self.rules()? })
    }

    fn read_skill(&self, path: &str) -> Result<String, Refused> {
        let path = self.expand(path.trim());
        let file = if path.is_dir() { path.join("SKILL.md") } else { path };
        fs::read_to_string(&file).map_err(|_| Refused::Failed("No SKILL.md there.".into()))
    }
}

impl WorkspaceEditor for LiveWorkspace {
    fn apply(&self, _: Change) -> Result<(), Refused> {
        Err(Refused::ReadOnly)
    }

    fn check(&self, _: &str) -> Result<State, Refused> {
        Ok(State::Unknown(NOT_CHECKED.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fb-settings-live-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_servers_skills_and_rules_from_disk() {
        let home = scratch("home");
        let folder = home.join("src/app");
        fs::create_dir_all(folder.join(".claude")).unwrap();
        fs::create_dir_all(folder.join(".jev/skills/review")).unwrap();
        fs::write(folder.join(".mcp.json"), r#"{"mcpServers":{"github":{"url":"https://x/mcp"},"pw":{"command":"npx","args":["pw","--headless"]}}}"#).unwrap();
        fs::write(folder.join(".claude/settings.local.json"), r#"{"permissions":{"allow":["Bash(cargo test:*)"],"additionalDirectories":["~/notes"]}}"#).unwrap();
        fs::write(folder.join(".jev/skills/review/SKILL.md"), "---\nname: review\ndescription: Reviews\n---\nBody").unwrap();
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::write(home.join(".claude/settings.json"), r#"{"permissions":{"allow":["Bash(ls:*)"]},"other":1}"#).unwrap();
        let live = LiveWorkspace::new(folder.clone(), home.clone());
        let c = live.load().unwrap();
        assert_eq!(c.servers.len(), 2);
        assert_eq!(&*c.servers[1].target, "npx pw --headless");
        assert_eq!(c.skills.len(), 1);
        assert_eq!(&*c.skills[0].description, "Reviews");
        let texts: Vec<&str> = c.rules.iter().map(|r| &*r.text).collect();
        assert_eq!(texts, ["Bash(cargo test:*)", &format!("Read(/{}/notes/**)", home.display()), "Bash(ls:*)"]);
        assert_eq!(live.apply(Change::RemoveRule("x".into())), Err(Refused::ReadOnly));
        assert!(live.read_skill(".jev/skills/review").is_ok());
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn a_broken_file_is_named() {
        let home = scratch("broken");
        fs::write(home.join(".mcp.json"), "{nope").unwrap();
        let live = LiveWorkspace::new(home.clone(), home.join("nohome"));
        assert!(matches!(live.load(), Err(Refused::Failed(why)) if why.contains(".mcp.json")));
        let _ = fs::remove_dir_all(&home);
    }
}
