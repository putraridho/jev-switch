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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_counts_its_lines() {
        let change = Change { path: "a.rs".into(), removed: vec!["x".into()], added: vec!["y".into(), "z".into()] };
        assert_eq!(change.counts(), (2, 1));
        assert_eq!(Call::Edit(change).tool(), "Edit");
        assert_eq!(Call::Command("ls".into()).tool(), "Bash");
    }
}
