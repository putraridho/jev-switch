//! Skills: where each lives, whether models are offered it, what is wrong with it, what a
//! reload changed, and reading a `SKILL.md`'s name and description. Pure.

use std::sync::Arc;

use super::status::Health;
use super::summary::Summary;
use super::workspace::{holds, segment, Listed};

/// Where a skill lives: the list's groups, in order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Scope {
    /// This folder (`.jev/skills`, `.claude/skills`).
    Project,
    /// The user's, for every project.
    You,
    /// A plugin's ("jev-git 1.2").
    Plugin(Arc<str>),
}

/// The list's groups.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    /// "This project".
    Project,
    /// "You, every project".
    You,
    /// "Plugins".
    Plugins,
}

impl Group {
    /// The groups, in the list's order.
    pub const ALL: [Self; 3] = [Self::Project, Self::You, Self::Plugins];

    /// Its title.
    pub fn title(self) -> &'static str {
        match self {
            Self::Project => "This project",
            Self::You => "You, every project",
            Self::Plugins => "Plugins",
        }
    }

    /// The folders named beside the title.
    pub fn file(self) -> Option<&'static str> {
        match self {
            Self::Project => Some(".jev/skills · .claude/skills"),
            Self::You => Some(USER_FOLDER),
            Self::Plugins => None,
        }
    }

    /// The line under the title.
    pub fn purpose(self) -> Option<&'static str> {
        (self == Self::Plugins).then_some("Plugin skills can't be removed here; turn them off instead.")
    }
}

/// The user's skills folder.
pub const USER_FOLDER: &str = "~/.config/jev-code/skills";

impl Scope {
    /// Its group.
    pub fn group(&self) -> Group {
        match self {
            Self::Project => Group::Project,
            Self::You => Group::You,
            Self::Plugin(_) => Group::Plugins,
        }
    }

    /// The detail's "Scope".
    pub fn words(&self) -> String {
        match self {
            Self::Project => "This project".into(),
            Self::You => "You, every project".into(),
            Self::Plugin(name) => format!("Plugin {name}"),
        }
    }
}

/// A skill.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Skill {
    /// Its name.
    pub name: Arc<str>,
    /// Where it lives.
    pub scope: Scope,
    /// Its description, which tells models when to use it.
    pub description: Arc<str>,
    /// Its folder.
    pub path: Arc<str>,
    /// Offered to models.
    pub on: bool,
    /// Its files.
    pub files: Vec<Arc<str>>,
    /// The start of its `SKILL.md`.
    pub text: Arc<str>,
    /// Changes whenever its files change on disk (their modified time).
    pub revision: u64,
}

impl Listed for Skill {
    fn key(&self) -> &str {
        &self.name
    }

    fn matches(&self, needle: &str) -> bool {
        holds(&self.name, needle) || holds(&self.description, needle)
    }
}

impl Skill {
    /// What is wrong with it.
    pub fn problem(&self) -> Option<&'static str> {
        self.description.trim().is_empty().then_some("SKILL.md has no description, so models can't tell when to use it")
    }

    /// Whether it can be removed here (plugin skills can't).
    pub fn removable(&self) -> bool {
        !matches!(self.scope, Scope::Plugin(_))
    }

    /// The detail's "Files": the names, or how many when there are many.
    pub fn files_line(&self) -> String {
        if self.files.len() > 4 {
            format!("{} files", self.files.len())
        } else {
            self.files.iter().map(|f| &**f).collect::<Vec<_>>().join(" · ")
        }
    }

    /// The remove dialog's question.
    pub fn remove_title(&self) -> String {
        format!("Remove {}?", self.name)
    }
}

/// The remove dialog's text, before and after the folder.
pub const REMOVE_BODY: (&str, &str) = ("Its folder moves to the trash: ", ". You can restore it from there. Turns that already started keep it.");

/// The list's filter segments.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Filter {
    /// Every skill.
    All,
    /// Those offered to models.
    On,
    /// Those with a problem.
    Problems,
}

impl Filter {
    /// The segments.
    pub const ALL: [Self; 3] = [Self::All, Self::On, Self::Problems];

    /// Whether it keeps `skill`.
    pub fn keeps(self, skill: &Skill) -> bool {
        match self {
            Self::All => true,
            Self::On => skill.on,
            Self::Problems => skill.problem().is_some(),
        }
    }

    /// Its label with the count it keeps ("On 4").
    pub fn label(self, skills: &[Skill]) -> String {
        let word = match self {
            Self::All => "All",
            Self::On => "On",
            Self::Problems => "Problems",
        };
        segment(word, skills.iter().filter(|s| self.keeps(s)).count())
    }
}

/// The compact index's line ("4 of 6 on · 1 problem").
pub fn summary(skills: &[Skill]) -> Summary {
    let on = skills.iter().filter(|s| s.on).count();
    let problems = skills.iter().filter(|s| s.problem().is_some()).count();
    let mut text = format!("{on} of {} on", skills.len());
    if problems > 0 {
        text.push_str(&format!(" · {problems} problem{}", if problems == 1 { "" } else { "s" }));
    }
    Summary { mark: None, text }
}

/// What a reload found: the skills read, and the names of those whose files changed.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Reloaded {
    /// How many skills were read.
    pub count: usize,
    /// Those whose files changed since the last read.
    pub changed: Vec<Arc<str>>,
    /// How many have a problem.
    pub problems: usize,
}

impl Reloaded {
    /// Compares the skills before and after a reload.
    pub fn between(before: &[Skill], after: &[Skill]) -> Self {
        let changed = after
            .iter()
            .filter(|new| before.iter().any(|old| old.name == new.name && old.scope == new.scope && old.revision != new.revision))
            .map(|s| Arc::clone(&s.name))
            .collect();
        Self { count: after.len(), changed, problems: after.iter().filter(|s| s.problem().is_some()).count() }
    }

    /// The banner: "Reloaded 6 skills from disk: 1 changed, 1 has a problem. …".
    pub fn banner(&self) -> String {
        let mut found = Vec::new();
        if !self.changed.is_empty() {
            found.push(format!("{} changed", self.changed.len()));
        }
        match self.problems {
            0 => {}
            1 => found.push("1 has a problem".into()),
            n => found.push(format!("{n} have a problem")),
        }
        let noun = if self.count == 1 { "skill" } else { "skills" };
        let found = if found.is_empty() { "nothing changed".into() } else { found.join(", ") };
        format!("Reloaded {} {noun} from disk: {found}. Turns that already started keep the old text.", self.count)
    }

    /// Whether `name` changed.
    pub fn changed(&self, name: &str) -> bool {
        self.changed.iter().any(|n| &**n == name)
    }
}

/// The detail's switch row.
pub const OFFERED: (&str, &str) = ("Offered to models", "Off skills are never offered.");

/// A `SKILL.md`'s front matter: its name and description.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FrontMatter {
    /// `name:`.
    pub name: String,
    /// `description:`.
    pub description: String,
}

/// Reads the front matter between the leading `---` lines; `None` without one.
pub fn front_matter(text: &str) -> Option<FrontMatter> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let mut found = FrontMatter::default();
    for line in lines {
        if line.trim() == "---" {
            return Some(found);
        }
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim().trim_matches(['"', '\'']).to_owned();
            match key.trim() {
                "name" => found.name = value,
                "description" => found.description = value,
                _ => {}
            }
        }
    }
    None
}

/// What "Folder or file" found: the line under the field, and whether it can be added.
pub fn found_line(front: Option<&FrontMatter>) -> (&'static str, bool) {
    match front {
        Some(f) if !f.name.is_empty() && !f.description.is_empty() => ("✓ Found SKILL.md with a name and a description.", true),
        Some(f) if f.name.is_empty() => ("SKILL.md has no name.", false),
        Some(_) => ("SKILL.md has no description, so models can't tell when to use it.", false),
        None => ("No SKILL.md there.", false),
    }
}

/// Where the text typed into "Folder or SKILL.md" / "Git URL" points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    /// A folder holding `SKILL.md`, or the file.
    Folder,
    /// A git repository, written out far enough to ask for.
    Git,
    /// The start of a git address: nothing to ask for yet.
    GitTyping,
}

/// What `text` points at: an address that starts `https://`, `http://`, `ssh://` or `git@` is a
/// git repository (complete once it has a host and a path), anything else a path.
pub fn origin(text: &str) -> Origin {
    let text = text.trim();
    let after = ["https://", "http://", "ssh://"].iter().find_map(|scheme| text.strip_prefix(scheme));
    let complete = match (after, text.strip_prefix("git@")) {
        (Some(rest), _) => rest.split_once('/').is_some_and(|(host, path)| !host.is_empty() && !path.is_empty()),
        (None, Some(rest)) => rest.split_once(':').is_some_and(|(host, path)| !host.is_empty() && !path.is_empty()),
        (None, None) => return Origin::Folder,
    };
    if complete {
        Origin::Git
    } else {
        Origin::GitTyping
    }
}

/// Where a new skill is added.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AddTo {
    /// This project's `.jev/skills`.
    Project,
    /// The user's skills folder.
    You,
}

impl AddTo {
    /// The choices, in order.
    pub const ALL: [Self; 2] = [Self::Project, Self::You];

    /// Its name, and the folder the skill named `name` lands in.
    pub fn words(self, name: &str) -> (&'static str, String) {
        match self {
            Self::Project => ("This project", format!(".jev/skills/{name}")),
            Self::You => ("You, every project", format!("{USER_FOLDER}/{name}")),
        }
    }

    /// Its scope.
    pub fn scope(self) -> Scope {
        match self {
            Self::Project => Scope::Project,
            Self::You => Scope::You,
        }
    }
}

/// The health shown for a skill's row: a problem, else nothing.
pub fn health(skill: &Skill) -> Option<Health> {
    skill.problem().map(|_| Health::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, on: bool, description: &str, revision: u64) -> Skill {
        Skill {
            name: name.into(),
            scope: Scope::You,
            description: description.into(),
            path: "~/x".into(),
            on,
            files: vec!["SKILL.md".into()],
            text: "".into(),
            revision,
        }
    }

    #[test]
    fn a_missing_description_is_a_problem() {
        assert!(skill("a", true, " ", 0).problem().is_some());
        assert!(skill("a", true, "Does a", 0).problem().is_none());
    }

    #[test]
    fn filters_and_summary_count() {
        let list = [skill("a", true, "x", 0), skill("b", false, "", 0), skill("c", true, "y", 0)];
        assert_eq!(Filter::On.label(&list), "On 2");
        assert_eq!(Filter::Problems.label(&list), "Problems 1");
        assert_eq!(summary(&list).text, "2 of 3 on · 1 problem");
    }

    #[test]
    fn reload_reports_changes_and_problems() {
        let before = [skill("a", true, "x", 1), skill("b", false, "", 1)];
        let after = [skill("a", true, "x", 2), skill("b", false, "", 1)];
        let r = Reloaded::between(&before, &after);
        assert!(r.changed("a") && !r.changed("b"));
        assert_eq!(r.banner(), "Reloaded 2 skills from disk: 1 changed, 1 has a problem. Turns that already started keep the old text.");
    }

    #[test]
    fn front_matter_is_read() {
        let f = front_matter("---\nname: strict-review\ndescription: \"Review it\"\n---\nBody").unwrap();
        assert_eq!(f.name, "strict-review");
        assert_eq!(f.description, "Review it");
        assert!(found_line(Some(&f)).1);
        assert_eq!(front_matter("no"), None);
        assert!(!found_line(None).1);
    }

    #[test]
    fn many_files_are_counted() {
        let mut s = skill("a", true, "x", 0);
        s.files = (0..9).map(|i| Arc::from(format!("f{i}"))).collect();
        assert_eq!(s.files_line(), "9 files");
    }

    #[test]
    fn an_address_is_git_once_it_has_a_host_and_a_path() {
        assert_eq!(origin("~/skills/review"), Origin::Folder);
        assert_eq!(origin("/home/me/SKILL.md"), Origin::Folder);
        assert_eq!(origin("https://github.com/acme/skills"), Origin::Git);
        assert_eq!(origin(" git@github.com:acme/skills.git "), Origin::Git);
        assert_eq!(origin("ssh://git@host/acme/skills"), Origin::Git);
        assert_eq!(origin("https://github.c"), Origin::GitTyping);
        assert_eq!(origin("https://"), Origin::GitTyping);
        assert_eq!(origin("git@github.com:"), Origin::GitTyping);
    }
}
