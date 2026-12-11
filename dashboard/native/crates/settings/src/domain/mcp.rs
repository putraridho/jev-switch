//! MCP servers: where each is defined, how it runs, where it stands, and every sentence the
//! MCP servers page shows about them. Pure.

use std::sync::Arc;

use super::status::Health;
use super::summary::Summary;
use super::workspace::{holds, segment, Listed};

/// The provider whose own config defines a server.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Provider {
    /// Claude (`~/.claude.json`).
    Claude,
    /// Codex (`~/.codex/config.toml`).
    Codex,
    /// Antigravity (`~/.gemini/config/mcp_config.json`).
    Antigravity,
}

impl Provider {
    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
        }
    }

    /// The file its servers live in.
    pub fn file(self) -> &'static str {
        match self {
            Self::Claude => "~/.claude.json",
            Self::Codex => "~/.codex/config.toml",
            Self::Antigravity => "~/.gemini/config/mcp_config.json",
        }
    }
}

/// Where a server is defined: the list's groups, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    /// This folder's `.mcp.json`.
    Project,
    /// A provider's own config, for every project.
    Provider(Provider),
    /// Part of Flashboard.
    BuiltIn,
}

/// The list's groups.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    /// "This project".
    Project,
    /// "From your providers".
    Providers,
    /// "Built in".
    BuiltIn,
}

impl Group {
    /// The groups, in the list's order.
    pub const ALL: [Self; 3] = [Self::Project, Self::Providers, Self::BuiltIn];

    /// Its title.
    pub fn title(self) -> &'static str {
        match self {
            Self::Project => "This project",
            Self::Providers => "From your providers",
            Self::BuiltIn => "Built in",
        }
    }

    /// The file named beside the title.
    pub fn file(self) -> Option<&'static str> {
        (self == Self::Project).then_some(PROJECT_FILE)
    }

    /// The line under the title.
    pub fn purpose(self) -> Option<&'static str> {
        match self {
            Self::Project => Some("Shared with anyone who opens this folder."),
            Self::Providers => Some("Set up in Claude, Codex or Antigravity; they apply to every project."),
            Self::BuiltIn => None,
        }
    }
}

/// The project's MCP file.
pub const PROJECT_FILE: &str = ".mcp.json";

impl Source {
    /// Its group.
    pub fn group(self) -> Group {
        match self {
            Self::Project => Group::Project,
            Self::Provider(_) => Group::Providers,
            Self::BuiltIn => Group::BuiltIn,
        }
    }

    /// Its name ("This project", "Codex", "Built in").
    pub fn name(self) -> &'static str {
        match self {
            Self::Project => "This project",
            Self::Provider(p) => p.name(),
            Self::BuiltIn => "Built in",
        }
    }

    /// The file it lives in; `None` when built in.
    pub fn file(self) -> Option<&'static str> {
        match self {
            Self::Project => Some(PROJECT_FILE),
            Self::Provider(p) => Some(p.file()),
            Self::BuiltIn => None,
        }
    }
}

/// How a server runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Transport {
    /// Over HTTP, at a URL.
    Http,
    /// A command Flashboard starts.
    Command,
    /// Inside Flashboard.
    BuiltIn,
}

impl Transport {
    /// The detail's "Type".
    pub fn name(self) -> &'static str {
        match self {
            Self::Http => "HTTP server",
            Self::Command => "Command server",
            Self::BuiltIn => "Built in",
        }
    }
}

/// Where a server stands.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum State {
    /// Connected.
    Connected,
    /// It needs the user to sign in.
    NeedsSignIn,
    /// It failed, and why ("connection refused (127.0.0.1:5432)").
    Failed(Arc<str>),
    /// Turned off, and where ("in Claude's settings").
    Off(Arc<str>),
    /// Not checked, and why ("Antigravity doesn't report health").
    Unknown(Arc<str>),
    /// Being checked.
    Checking,
}

impl State {
    /// Its mark.
    pub fn health(&self) -> Health {
        match self {
            Self::Connected => Health::Ok,
            Self::NeedsSignIn => Health::NeedsYou,
            Self::Failed(_) => Health::Failed,
            Self::Off(_) => Health::Off,
            Self::Unknown(_) => Health::Unknown,
            Self::Checking => Health::Checking,
        }
    }

    /// The words ("Failed: connection refused (127.0.0.1:5432)").
    pub fn words(&self) -> String {
        match self {
            Self::Connected => "Connected".into(),
            Self::NeedsSignIn => "Needs sign-in".into(),
            Self::Failed(why) => format!("Failed: {why}"),
            Self::Off(place) => format!("Off {place}"),
            Self::Unknown(why) => format!("Not checked: {why}"),
            Self::Checking => "Checking…".into(),
        }
    }
}

/// An MCP server.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Server {
    /// Its name.
    pub name: Arc<str>,
    /// Where it is defined.
    pub source: Source,
    /// How it runs.
    pub transport: Transport,
    /// What runs: the URL or the command.
    pub target: Arc<str>,
    /// Where it stands.
    pub state: State,
    /// How many tools it offers.
    pub tool_count: usize,
    /// Some of its tools' names.
    pub tools: Vec<Arc<str>>,
    /// Who uses it ("Claude, Codex").
    pub used_by: Arc<str>,
    /// Minutes since it was last checked.
    pub checked_mins: Option<u32>,
}

impl Listed for Server {
    fn key(&self) -> &str {
        &self.name
    }

    fn matches(&self, needle: &str) -> bool {
        holds(&self.name, needle) || holds(&self.target, needle) || holds(self.source.name(), needle)
    }
}

/// An action offered on the row itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowAction {
    /// "Sign in".
    SignIn,
    /// "↻ Retry".
    Retry,
}

impl RowAction {
    /// Its label.
    pub fn label(self) -> &'static str {
        match self {
            Self::SignIn => "Sign in",
            Self::Retry => "↻ Retry",
        }
    }
}

impl Server {
    /// The row's second line: the tools when connected, else where it stands.
    pub fn line(&self) -> String {
        match self.state {
            State::Connected => format!("{} tools", self.tool_count),
            _ => self.state.words(),
        }
    }

    /// The action offered on the row.
    pub fn action(&self) -> Option<RowAction> {
        match self.state {
            State::NeedsSignIn => Some(RowAction::SignIn),
            State::Failed(_) => Some(RowAction::Retry),
            _ => None,
        }
    }

    /// Whether it can be removed here (built-in servers can't).
    pub fn removable(&self) -> bool {
        self.source != Source::BuiltIn
    }

    /// "checked 1 min ago".
    pub fn checked(&self) -> Option<String> {
        self.checked_mins.map(|m| match m {
            0 => "checked just now".into(),
            1 => "checked 1 min ago".into(),
            m => format!("checked {m} min ago"),
        })
    }

    /// The detail's "Defined in" after the file ("Codex", "Claude, for you").
    pub fn defined_by(&self) -> &'static str {
        self.source.name()
    }

    /// The tools beyond those named ("+30 more"); `None` when every one is named.
    pub fn more_tools(&self) -> Option<String> {
        let more = self.tool_count.saturating_sub(self.tools.len());
        (more > 0).then(|| format!("+{more} more"))
    }

    /// The remove dialog's question.
    pub fn remove_title(&self) -> String {
        format!("Remove {}?", self.name)
    }

    /// The remove dialog's text, before and after the file it names.
    pub fn remove_body(&self) -> (String, Option<&'static str>, &'static str) {
        let after = "). A turn that is running keeps it until the turn ends. The rest of the file is left as it is.";
        match self.source {
            Source::Project => ("It's taken out of this project's config (".into(), Some(PROJECT_FILE), after),
            Source::Provider(p) => (format!("It's taken out of {}'s config (", p.name()), Some(p.file()), after),
            Source::BuiltIn => ("Built-in servers can't be removed.".into(), None, ""),
        }
    }
}

/// The list's filter segments.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Filter {
    /// Every server.
    All,
    /// Connected ones.
    Connected,
    /// Those needing sign-in or failed.
    NeedsYou,
    /// Off or not checked.
    Off,
}

impl Filter {
    /// The segments at a width: under 400 px only All and Needs you fit.
    pub fn at(width: f32) -> &'static [Self] {
        if width < 400.0 {
            &[Self::All, Self::NeedsYou]
        } else {
            &[Self::All, Self::Connected, Self::NeedsYou, Self::Off]
        }
    }

    /// Whether it keeps `server`.
    pub fn keeps(self, server: &Server) -> bool {
        matches!(
            (self, &server.state),
            (Self::All, _)
                | (Self::Connected, State::Connected)
                | (Self::NeedsYou, State::NeedsSignIn | State::Failed(_))
                | (Self::Off, State::Off(_) | State::Unknown(_))
        )
    }

    /// Its word.
    pub fn word(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Connected => "Connected",
            Self::NeedsYou => "Needs you",
            Self::Off => "Off",
        }
    }

    /// Its label with the count it keeps ("Needs you 2").
    pub fn label(self, servers: &[Server]) -> String {
        segment(self.word(), servers.iter().filter(|s| self.keeps(s)).count())
    }
}

/// The nav's mark: ✗ when a server failed.
pub fn worst(servers: &[Server]) -> Option<Health> {
    servers.iter().any(|s| matches!(s.state, State::Failed(_))).then_some(Health::Failed)
}

/// The compact index's line: what needs the user, else how many are connected.
pub fn summary(servers: &[Server]) -> Summary {
    let failed = servers.iter().filter(|s| matches!(s.state, State::Failed(_))).count();
    let sign_in = servers.iter().filter(|s| s.state == State::NeedsSignIn).count();
    let needs = |n: usize| format!("{n} needs sign-in");
    match (failed, sign_in) {
        (0, 0) => Summary { mark: None, text: format!("{} connected", servers.iter().filter(|s| s.state == State::Connected).count()) },
        (0, n) => Summary { mark: Some(Health::NeedsYou), text: needs(n) },
        (f, 0) => Summary { mark: Some(Health::Failed), text: format!("{f} failed") },
        (f, n) => Summary { mark: Some(Health::Failed), text: format!("{f} failed · {} {}", Health::NeedsYou.glyph(), needs(n)) },
    }
}

/// The banner while reloading.
pub const RELOADING: &str =
    "Reloading. Re-reading .mcp.json and the Claude, Codex and Antigravity configs, then checking each server. Running turns keep their tools until they end.";

/// The empty page's title and text.
pub const EMPTY_TITLE: &str = "No MCP servers yet";
/// The empty page's text.
pub const EMPTY_TEXT: &str =
    "MCP servers give the agents tools such as GitHub, a browser or your database. Add one for this project, or add it in Claude or Codex and press Reload.";

/// The sign-in panel's note.
pub const SIGN_IN_NOTE: &str = "Only HTTP servers configured for Claude or Codex can sign in. Command servers use keys in their environment instead.";

/// Where a new server is added.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AddTo {
    /// This project's `.mcp.json`.
    Project,
    /// Claude's config, for every project.
    Claude,
    /// Codex's config, for every project.
    Codex,
}

impl AddTo {
    /// The choices, in order.
    pub const ALL: [Self; 3] = [Self::Project, Self::Claude, Self::Codex];

    /// Its name and where it writes.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Project => ("This project", ".mcp.json · shared with this folder"),
            Self::Claude => ("Claude, for you", "~/.claude.json · every project"),
            Self::Codex => ("Codex, for you", "~/.codex/config.toml · every project"),
        }
    }

    /// Where the server will be defined.
    pub fn source(self) -> Source {
        match self {
            Self::Project => Source::Project,
            Self::Claude => Source::Provider(Provider::Claude),
            Self::Codex => Source::Provider(Provider::Codex),
        }
    }
}

/// What was pasted into "URL or command": an HTTP server, a command, or nothing yet.
pub fn detect(input: &str) -> Option<Transport> {
    let input = input.trim();
    if input.is_empty() {
        None
    } else if input.starts_with("https://") || input.starts_with("http://") {
        Some(Transport::Http)
    } else {
        Some(Transport::Command)
    }
}

/// The name suggested for what was pasted ("uvx mcp-server-fetch" → "fetch",
/// "https://mcp.linear.app/sse" → "linear").
pub fn suggest_name(input: &str) -> String {
    let input = input.trim();
    let raw = match detect(input) {
        Some(Transport::Http) => {
            let host = input.split("://").nth(1).unwrap_or_default().split(['/', ':']).next().unwrap_or_default();
            host.split('.').find(|part| !matches!(*part, "mcp" | "www" | "api" | "")).unwrap_or(host).to_owned()
        }
        Some(_) => {
            let word = input.split_whitespace().rfind(|w| !w.starts_with('-')).unwrap_or_default();
            // "@scope/pkg@1.2" → the path's parts without versions; the last that says more
            // than "mcp" or "index" names it.
            let parts: Vec<&str> = word.split('/').map(|p| p.trim_start_matches('@').split('@').next().unwrap_or_default()).collect();
            let plain = |p: &&str| {
                let p = p.trim_end_matches(".js").trim_end_matches(".py").trim_end_matches(".ts");
                !matches!(p, "" | "~" | "." | ".." | "mcp" | "index" | "main" | "server" | "dist" | "build")
            };
            let word = parts.iter().copied().rev().find(plain).unwrap_or_default();
            let word = word.trim_start_matches("mcp-server-").trim_start_matches("server-").trim_start_matches("mcp-");
            word.trim_end_matches("-mcp").trim_end_matches(".js").trim_end_matches(".py").trim_end_matches(".ts").to_owned()
        }
        None => String::new(),
    };
    raw.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>().trim_matches('-').to_owned()
}

/// Whether `name` is a valid server name: letters, digits and - only.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The line under "URL or command": what to paste, and what was found.
pub fn detected(input: &str) -> Option<&'static str> {
    detect(input).map(|t| match t {
        Transport::Http => "✓ Detected: HTTP server.",
        _ => "✓ Detected: command server.",
    })
}

/// `KEY=value` pairs from the environment field (lines or spaces between them); `Err` names the
/// first that isn't one.
pub fn parse_env(text: &str) -> Result<Vec<(String, String)>, String> {
    text.split_whitespace()
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => Ok((key.to_owned(), value.to_owned())),
            _ => Err(format!("“{pair}” isn't KEY=value.")),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str, state: State) -> Server {
        Server {
            name: name.into(),
            source: Source::Provider(Provider::Codex),
            transport: Transport::Command,
            target: "uvx x".into(),
            state,
            tool_count: 3,
            tools: vec!["a".into()],
            used_by: "Codex".into(),
            checked_mins: Some(1),
        }
    }

    #[test]
    fn rows_say_tools_or_where_they_stand() {
        assert_eq!(server("a", State::Connected).line(), "3 tools");
        assert_eq!(server("a", State::Failed("refused".into())).line(), "Failed: refused");
        assert_eq!(server("a", State::Failed("x".into())).action(), Some(RowAction::Retry));
        assert_eq!(server("a", State::Connected).more_tools().as_deref(), Some("+2 more"));
        assert_eq!(server("a", State::Connected).checked().as_deref(), Some("checked 1 min ago"));
    }

    #[test]
    fn filters_count_what_they_keep() {
        let list = [server("a", State::Connected), server("b", State::NeedsSignIn), server("c", State::Off("x".into())), server("d", State::Unknown("y".into()))];
        assert_eq!(Filter::NeedsYou.label(&list), "Needs you 1");
        assert_eq!(Filter::Off.label(&list), "Off 2");
        assert_eq!(Filter::at(360.0).len(), 2);
        assert_eq!(summary(&list).text, "1 needs sign-in");
        assert_eq!(worst(&list), None);
    }

    #[test]
    fn summary_puts_failures_first() {
        let list = [server("a", State::Failed("x".into())), server("b", State::NeedsSignIn)];
        assert_eq!(summary(&list), Summary { mark: Some(Health::Failed), text: "1 failed · ◌ 1 needs sign-in".into() });
        assert_eq!(worst(&list), Some(Health::Failed));
    }

    #[test]
    fn names_are_suggested_from_what_was_pasted() {
        assert_eq!(suggest_name("uvx mcp-server-fetch"), "fetch");
        assert_eq!(suggest_name("npx @playwright/mcp@latest --headless"), "playwright");
        assert_eq!(suggest_name("https://mcp.linear.app/sse"), "linear");
        assert_eq!(suggest_name("node ~/mcp/docs-search/index.js"), "docs-search");
        assert_eq!(detect("https://x"), Some(Transport::Http));
        assert_eq!(detect("  "), None);
        assert!(valid_name("docs-2") && !valid_name("a b") && !valid_name(""));
    }

    #[test]
    fn env_pairs_are_checked() {
        assert_eq!(parse_env("A=1\nB_2=x"), Ok(vec![("A".into(), "1".into()), ("B_2".into(), "x".into())]));
        assert!(parse_env("nope").is_err());
        assert_eq!(parse_env(""), Ok(vec![]));
    }

    #[test]
    fn remove_names_the_file() {
        let (before, file, _) = server("a", State::Connected).remove_body();
        assert_eq!(before, "It's taken out of Codex's config (");
        assert_eq!(file, Some("~/.codex/config.toml"));
    }
}
