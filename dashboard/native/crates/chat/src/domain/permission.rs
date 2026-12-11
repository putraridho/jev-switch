//! A tool call waiting for your approval: what it wants to do, in the card's terms. The
//! adapter turns the provider's request into this; the screen turns it into the card.

use super::transcript::Text;


/// What a tool call wants to do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Call {
    /// Run a command (its whole text, which may span lines).
    Command(Text),
    /// Change a file, with the lines it adds and removes.
    Edit(Change),
    /// Any other tool, by name and what it was given.
    Tool {
        /// The tool ("WebFetch").
        name: Text,
        /// A line saying what it does.
        summary: Text,
    },
}

/// The change an edit would make.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Change {
    /// The file.
    pub path: Text,
    /// Lines it removes.
    pub removed: Vec<Text>,
    /// Lines it adds.
    pub added: Vec<Text>,
}

/// A tool call waiting for you.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Waiting {
    /// The request's identity.
    pub request_id: Text,
    /// What it wants.
    pub call: Call,
    /// What "Always allow" would remember; `None` when policy does not offer it.
    pub always: Option<Text>,
    /// A place outside the working folder it reaches, when it does.
    pub outside: Option<Text>,
}

impl Call {
    /// The tool's name for a call that is a command or an edit, else its own.
    pub fn tool(&self) -> &str {
        match self {
            Self::Command(_) => "Bash",
            Self::Edit(_) => "Edit",
            Self::Tool { name, .. } => name,
        }
    }
}

impl Change {
    /// A line count per side: `(added, removed)`.
    pub fn counts(&self) -> (u32, u32) {
        let count = |lines: &[Text]| u32::try_from(lines.len()).unwrap_or(u32::MAX);
        (count(&self.added), count(&self.removed))
    }
}

/// The most characters "Always allow …" names, so the button never pushes Deny off the card.
pub const ALWAYS_WORDS_MAX: usize = 44;

/// What "Always allow" remembers, in words: Claude Code's rules (`Edit(//home/a/p/src/x.js)`,
/// `Bash(npm test:*)`, `folder /home/a/p/out`) read as the file, folder or command, short.
pub fn always_words(saved: &str) -> String {
    let words: Vec<String> = saved.split(", ").map(|part| part.split(" and ").map(rule_words).collect::<Vec<_>>().join(" and ")).collect();
    shorten(&words.join(", "), ALWAYS_WORDS_MAX)
}

/// One rule in words.
fn rule_words(rule: &str) -> String {
    let rule = rule.trim();
    if let Some(folder) = rule.strip_prefix("folder ") {
        return format!("folder {}", tail_of(folder));
    }
    let Some((tool, inner)) = rule.strip_suffix(')').and_then(|r| r.split_once('(')) else { return rule.to_owned() };
    let place = |verb: &str, of: &str| match inner.trim_start_matches('/').strip_suffix("/**") {
        Some(folder) => format!("{verb} in {}/", tail_of(folder)),
        None => format!("{verb} {of} {}", tail_of(inner)),
    };
    match tool {
        "Edit" | "Write" | "MultiEdit" => place("edits", "to"),
        "Read" => place("reads", "of"),
        "Bash" => match inner.strip_suffix(":*") {
            Some(command) => format!("{command} …"),
            None => inner.to_owned(),
        },
        _ => rule.to_owned(),
    }
}

/// The last two parts of a path: enough to tell the file apart, short enough for a button.
fn tail_of(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    parts[parts.len().saturating_sub(2)..].join("/")
}

/// `text` cut to `max` characters, with an ellipsis where it was cut.
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_allow_names_the_file_or_command_in_words_and_stays_short() {
        assert_eq!(always_words("Edit(//home/a/proj/src/todos.js)"), "edits to src/todos.js");
        assert_eq!(always_words("Edit(//home/a/proj/src/**)"), "edits in proj/src/");
        assert_eq!(always_words("Bash(npm test:*)"), "npm test …");
        assert_eq!(always_words("Bash(cargo check)"), "cargo check");
        assert_eq!(always_words("Read(//etc/x) and folder /home/a/out"), "reads of etc/x and folder a/out");
        assert_eq!(always_words("pnpm test"), "pnpm test", "words already");
        let long = always_words(&format!("Bash({}:*)", "x".repeat(80)));
        assert!(long.chars().count() <= ALWAYS_WORDS_MAX && long.ends_with('…'), "{long}");
    }

    #[test]
    fn an_edit_counts_its_lines() {
        let change = Change { path: "a.rs".into(), removed: vec!["x".into()], added: vec!["y".into(), "z".into()] };
        assert_eq!(change.counts(), (2, 1));
        assert_eq!(Call::Edit(change).tool(), "Edit");
        assert_eq!(Call::Command("ls".into()).tool(), "Bash");
    }
}
