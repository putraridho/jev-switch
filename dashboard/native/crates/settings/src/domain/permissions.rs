//! Permission rules: reading a rule ("Bash(cargo test:*)") into what it allows, saying it in
//! plain words, and building one from the add form. Pure.

use std::sync::Arc;

use super::summary::Summary;
use super::folder::tilde;
use super::workspace::{holds, segment, Listed, Places};

/// Where a rule is saved: the list's groups, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    /// This folder's rules.
    Project,
    /// Extra folders agents may read.
    Folders,
    /// The user's, for every project; read only here.
    Yours,
}

/// The project's local settings, where Chat saves "Always allow".
pub const PROJECT_FILE: &str = ".claude/settings.local.json";
/// The user's settings.
pub const USER_FILE: &str = "~/.claude/settings.json";

impl Group {
    /// The groups, in the list's order.
    pub const ALL: [Self; 3] = [Self::Project, Self::Folders, Self::Yours];

    /// Its title.
    pub fn title(self) -> &'static str {
        match self {
            Self::Project => "This project",
            Self::Folders => "Extra folders",
            Self::Yours => "Yours, all projects",
        }
    }

    /// The file it is saved in.
    pub fn file(self) -> &'static str {
        match self {
            Self::Project | Self::Folders => PROJECT_FILE,
            Self::Yours => USER_FILE,
        }
    }

    /// The line under the title.
    pub fn purpose(self) -> Option<&'static str> {
        (self == Self::Yours).then_some("Read only here. Edit them in that file.")
    }

    /// Its rules can be changed here.
    pub fn editable(self) -> bool {
        self != Self::Yours
    }
}

/// What a rule allows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Allows<'a> {
    /// Running a command: any arguments after `prefix`, or exactly it.
    Command {
        /// The command.
        command: &'a str,
        /// Any arguments may follow.
        any: bool,
    },
    /// Editing files under a folder.
    Edit(&'a str),
    /// Reading files under a folder.
    Read(&'a str),
    /// A tool by name, or a rule this page can't read.
    Other(&'a str),
}

/// Reads `rule`.
pub fn allows(rule: &str) -> Allows<'_> {
    let Some((tool, rest)) = rule.split_once('(') else { return Allows::Other(rule) };
    let Some(inner) = rest.strip_suffix(')') else { return Allows::Other(rule) };
    match tool {
        "Bash" => match inner.strip_suffix(":*") {
            Some(command) => Allows::Command { command, any: true },
            None => Allows::Command { command: inner, any: false },
        },
        "Edit" | "Write" => Allows::Edit(folder_of(inner)),
        "Read" => Allows::Read(folder_of(inner)),
        _ => Allows::Other(rule),
    }
}

/// A rule's path without its `/**` and with `//` (absolute) as `/`.
fn folder_of(path: &str) -> &str {
    let path = path.trim_end_matches("/**").trim_end_matches("/*");
    path.strip_prefix('/').filter(|p| p.starts_with('/')).unwrap_or(path)
}

/// `folder` as the page writes it: inside Chat's folder relative to it, else from home.
fn place(folder: &str, places: &Places) -> String {
    let root = places.folder.trim_end_matches('/');
    match folder.strip_prefix(root).and_then(|rest| rest.strip_prefix('/')) {
        Some(inside) if !inside.is_empty() => inside.to_owned(),
        _ => tilde(folder, Some(&places.home)),
    }
}

/// A permission rule.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Rule {
    /// The rule as saved ("Bash(cargo test:*)").
    pub text: Arc<str>,
    /// Where it is saved.
    pub group: Group,
    /// When Chat added it ("28 Nov"), when it did.
    pub added: Option<Arc<str>>,
}

impl Listed for Rule {
    fn key(&self) -> &str {
        &self.text
    }

    fn matches(&self, needle: &str) -> bool {
        holds(&self.text, needle)
    }
}

impl Rule {
    /// What it allows.
    pub fn allows(&self) -> Allows<'_> {
        allows(&self.text)
    }

    /// In plain words ("Run any cargo test command", "Edit files in dashboard/src").
    pub fn plain(&self, places: &Places) -> String {
        match self.allows() {
            Allows::Command { command, any: true } => format!("Run any {command} command"),
            Allows::Command { any: false, .. } => "Run exactly this command".into(),
            Allows::Edit(folder) => format!("Edit files in {}", place(folder, places)),
            Allows::Read(folder) => format!("Read files in {}", place(folder, places)),
            Allows::Other(tool) => format!("Use {tool}"),
        }
    }

    /// The faint words after the plain ones: where it came from, or what it covers.
    pub fn note(&self) -> String {
        match (self.group, self.allows(), &self.added) {
            (Group::Yours, _, _) => format!("Edit in {USER_FILE}"),
            (Group::Folders, _, _) => "Extra folder agents may read".into(),
            (_, _, Some(day)) => format!("Always allow, from Chat on {day}"),
            (_, Allows::Command { any: false, .. }, None) => "Exact command only".into(),
            (_, Allows::Edit(_), None) => "Edits in this folder".into(),
            (_, Allows::Read(_), None) => "Reads in this folder".into(),
            (_, _, None) => "Added by hand".into(),
        }
    }

    /// The detail's sentence, around the plain words in bold: "Agents may **…** in this
    /// project without asking you first."
    pub fn sentence(&self, places: &Places) -> (&'static str, String, &'static str) {
        let rest = match self.group {
            Group::Yours => " in every project without asking you first.",
            _ => " in this project without asking you first.",
        };
        ("Agents may ", self.plain(places).to_lowercase(), rest)
    }

    /// The detail's "Kind".
    pub fn kind(&self) -> &'static str {
        match self.allows() {
            Allows::Command { .. } => "Command",
            Allows::Edit(_) => "Edits in a folder",
            Allows::Read(_) => "Reading a folder",
            Allows::Other(_) => "Tool",
        }
    }

    /// The detail's "Matches": the code part, then the words after it.
    pub fn matches_line(&self, places: &Places) -> (String, &'static str) {
        match self.allows() {
            Allows::Command { command, any: true } => (command.to_owned(), " with any arguments"),
            Allows::Command { command, any: false } => (command.to_owned(), " exactly"),
            Allows::Edit(folder) | Allows::Read(folder) => (place(folder, places), " and everything in it"),
            Allows::Other(tool) => (tool.to_owned(), ""),
        }
    }

    /// The detail's "Added".
    pub fn added_line(&self) -> Option<String> {
        self.added.as_ref().map(|day| format!("From Chat, {day}, when you chose Always allow"))
    }

    /// The toast after removing it.
    pub fn removed(&self) -> String {
        format!("Removed {}. Chat will ask again next time.", self.text)
    }
}

/// The detail's note under a rule that can be removed.
pub const REMOVE_NOTE: &str = "Removing it means Chat asks again next time.";
/// The detail's note under a read-only rule.
pub const READ_ONLY_NOTE: &str = "Read only here. Edit it in ~/.claude/settings.json.";

/// The list's filter segments.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Filter {
    /// Every rule.
    All,
    /// Those that can be changed here.
    Editable,
    /// The user's own.
    ReadOnly,
}

impl Filter {
    /// The segments.
    pub const ALL: [Self; 3] = [Self::All, Self::Editable, Self::ReadOnly];

    /// Whether it keeps `rule`.
    pub fn keeps(self, rule: &Rule) -> bool {
        match self {
            Self::All => true,
            Self::Editable => rule.group.editable(),
            Self::ReadOnly => !rule.group.editable(),
        }
    }

    /// Its label with the count it keeps ("Read only 2").
    pub fn label(self, rules: &[Rule]) -> String {
        let word = match self {
            Self::All => "All",
            Self::Editable => "Editable",
            Self::ReadOnly => "Read only",
        };
        segment(word, rules.iter().filter(|r| self.keeps(r)).count())
    }
}

/// The compact index's line ("7 rules, 2 read only").
pub fn summary(rules: &[Rule]) -> Summary {
    let fixed = rules.iter().filter(|r| !r.group.editable()).count();
    let noun = if rules.len() == 1 { "rule" } else { "rules" };
    let text = if fixed == 0 { format!("{} {noun}", rules.len()) } else { format!("{} {noun}, {fixed} read only", rules.len()) };
    Summary { mark: None, text }
}

/// What the add form builds a rule for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NewKind {
    /// A command.
    Command,
    /// Edits in a folder.
    Edit,
    /// Reading a folder.
    Read,
}

impl NewKind {
    /// The choices, in order.
    pub const ALL: [Self; 3] = [Self::Command, Self::Edit, Self::Read];

    /// Its segment's label; shorter at compact.
    pub fn label(self, compact: bool) -> &'static str {
        match (self, compact) {
            (Self::Command, false) => "A command",
            (Self::Edit, false) => "Edits in a folder",
            (Self::Read, false) => "Reading a folder",
            (Self::Command, true) => "Command",
            (Self::Edit, true) => "Edit folder",
            (Self::Read, true) => "Read folder",
        }
    }

    /// The field's label.
    pub fn field(self) -> &'static str {
        match self {
            Self::Command => "Command",
            Self::Edit | Self::Read => "Folder",
        }
    }
}

/// The add form's match choices for a command, with examples built from `command`.
pub fn match_choices(command: &str) -> [(&'static str, String); 2] {
    let command = if command.trim().is_empty() { "npm test" } else { command.trim() };
    [("Any arguments", format!("{command}, {command} -- --watch, …")), ("Exactly this command", command.to_owned())]
}

/// The rule the add form builds; `None` while the field is empty.
pub fn build(kind: NewKind, text: &str, any: bool, places: &Places) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Some(match kind {
        NewKind::Command if any => format!("Bash({text}:*)"),
        NewKind::Command => format!("Bash({text})"),
        NewKind::Edit | NewKind::Read => {
            let absolute = absolute(text, places);
            let tool = if kind == NewKind::Edit { "Edit" } else { "Read" };
            format!("{tool}(/{}/**)", absolute.trim_end_matches('/'))
        }
    })
}

/// `path` made absolute: `~` from home, a relative one from Chat's folder.
fn absolute(path: &str, places: &Places) -> String {
    if let Some(rest) = path.strip_prefix('~') {
        format!("{}{rest}", places.home.trim_end_matches('/'))
    } else if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("{}/{path}", places.folder.trim_end_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places { home: "/home/r".into(), folder: "/home/r/src/jev-switch".into() }
    }

    fn rule(text: &str, group: Group, added: Option<&str>) -> Rule {
        Rule { text: text.into(), group, added: added.map(Arc::from) }
    }

    #[test]
    fn rules_read_in_plain_words() {
        let p = places();
        assert_eq!(rule("Bash(cargo test:*)", Group::Project, None).plain(&p), "Run any cargo test command");
        assert_eq!(rule("Bash(git log --oneline -5)", Group::Project, None).plain(&p), "Run exactly this command");
        assert_eq!(rule("Edit(//home/r/src/jev-switch/dashboard/src/**)", Group::Project, None).plain(&p), "Edit files in dashboard/src");
        assert_eq!(rule("Read(//home/r/notes/**)", Group::Folders, None).plain(&p), "Read files in ~/notes");
        assert_eq!(rule("WebFetch", Group::Project, None).plain(&p), "Use WebFetch");
    }

    #[test]
    fn notes_say_where_a_rule_came_from() {
        assert_eq!(rule("Bash(a:*)", Group::Project, Some("28 Nov")).note(), "Always allow, from Chat on 28 Nov");
        assert_eq!(rule("Bash(a b)", Group::Project, None).note(), "Exact command only");
        assert_eq!(rule("Bash(ls:*)", Group::Yours, None).note(), "Edit in ~/.claude/settings.json");
        assert_eq!(rule("Edit(//x/**)", Group::Project, None).note(), "Edits in this folder");
    }

    #[test]
    fn details_explain_the_rule() {
        let p = places();
        let r = rule("Bash(cargo test:*)", Group::Project, Some("28 Nov"));
        assert_eq!(r.sentence(&p).1, "run any cargo test command");
        assert_eq!(r.matches_line(&p), ("cargo test".into(), " with any arguments"));
        assert_eq!(r.added_line().as_deref(), Some("From Chat, 28 Nov, when you chose Always allow"));
        assert_eq!(r.kind(), "Command");
    }

    #[test]
    fn the_add_form_builds_rules() {
        let p = places();
        assert_eq!(build(NewKind::Command, " npm test ", true, &p).as_deref(), Some("Bash(npm test:*)"));
        assert_eq!(build(NewKind::Command, "npm test", false, &p).as_deref(), Some("Bash(npm test)"));
        assert_eq!(build(NewKind::Edit, "dashboard/src", true, &p).as_deref(), Some("Edit(//home/r/src/jev-switch/dashboard/src/**)"));
        assert_eq!(build(NewKind::Read, "~/notes/", true, &p).as_deref(), Some("Read(//home/r/notes/**)"));
        assert_eq!(build(NewKind::Command, " ", true, &p), None);
        let built = build(NewKind::Edit, "dashboard/src", true, &p).unwrap();
        assert_eq!(rule(&built, Group::Project, None).plain(&p), "Edit files in dashboard/src");
    }

    #[test]
    fn filters_and_summary_count_read_only_rules() {
        let list = [rule("Bash(a:*)", Group::Project, None), rule("Bash(b:*)", Group::Yours, None)];
        assert_eq!(Filter::ReadOnly.label(&list), "Read only 1");
        assert_eq!(Filter::Editable.label(&list), "Editable 1");
        assert_eq!(summary(&list).text, "2 rules, 1 read only");
        assert_eq!(match_choices("")[1].1, "npm test");
    }
}
