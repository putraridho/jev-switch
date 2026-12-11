//! A turn's reasoning, folded: the closing line says "8 thoughts ›" and opens them; while the
//! turn streams, the latest thought shows on the Thinking row. The reasoning arrives as one
//! text; a thought is a paragraph of it.

use std::collections::HashSet;

use super::transcript::{Text, TurnId};

/// The reasoning split into thoughts (paragraphs separated by a blank line), each trimmed,
/// empty ones dropped.
pub fn split(reasoning: &str) -> Vec<Text> {
    let mut thoughts = Vec::new();
    let mut paragraph = String::new();
    let mut flush = |paragraph: &mut String| {
        let thought = paragraph.trim();
        if !thought.is_empty() {
            thoughts.push(Text::from(thought));
        }
        paragraph.clear();
    };
    for line in reasoning.lines() {
        if line.trim().is_empty() {
            flush(&mut paragraph);
        } else {
            if !paragraph.is_empty() {
                paragraph.push('\n');
            }
            paragraph.push_str(line);
        }
    }
    flush(&mut paragraph);
    thoughts
}

/// The latest thought as one line (its whitespace collapsed): what the Thinking row quotes.
/// `None` when nothing was thought yet.
pub fn latest(reasoning: &str) -> Option<String> {
    let last = split(reasoning).pop()?;
    Some(last.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Which turns have their thoughts unfolded. A view's state, not the transcript's: it lives
/// as long as the screen shows the session.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Unfolded(HashSet<TurnId>);

impl Unfolded {
    /// Opens `turn`'s thoughts when they are folded, folds them when open.
    pub fn toggle(&mut self, turn: TurnId) {
        if !self.0.remove(&turn) {
            self.0.insert(turn);
        }
    }

    /// Whether `turn`'s thoughts are open.
    pub fn is_open(&self, turn: TurnId) -> bool {
        self.0.contains(&turn)
    }

    /// Folds everything (another session is shown).
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thought_is_a_paragraph() {
        let thoughts = split("First,\nthe modal.\n\n\n  \nThen the store.\n\n");
        assert_eq!(thoughts.iter().map(|t| &**t).collect::<Vec<_>>(), ["First,\nthe modal.", "Then the store."]);
        assert!(split("  \n\n").is_empty());
        assert!(split("").is_empty());
    }

    #[test]
    fn the_latest_thought_is_one_line() {
        assert_eq!(latest("one\n\ntwo\n  words  here").as_deref(), Some("two words here"));
        assert_eq!(latest("\n\n"), None);
    }

    #[test]
    fn unfolding_toggles_per_turn() {
        let mut open = Unfolded::default();
        open.toggle(TurnId(2));
        assert!(open.is_open(TurnId(2)) && !open.is_open(TurnId(3)));
        open.toggle(TurnId(2));
        assert!(!open.is_open(TurnId(2)));
        open.toggle(TurnId(3));
        open.clear();
        assert!(!open.is_open(TurnId(3)));
    }
}
