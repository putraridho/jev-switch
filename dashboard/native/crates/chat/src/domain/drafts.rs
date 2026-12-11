//! The message you were typing in each session: kept when you open another session, and
//! (for saved sessions) between runs.

use std::collections::HashMap;

use super::sessions::SessionId;

/// The most a kept draft holds, in bytes; more is cut at a character edge. A paste of a whole
/// log is an attachment, not a draft.
pub const MAX_BYTES: usize = 64 * 1024;

/// What a draft is kept as: blank ones are not kept, long ones are cut.
fn kept(text: &str) -> Option<&str> {
    if text.trim().is_empty() {
        return None;
    }
    let mut end = text.len().min(MAX_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    Some(&text[..end])
}

/// Each session's draft.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Drafts(HashMap<SessionId, String>);

impl Drafts {
    /// Keeps `text` as `session`'s draft, or forgets the draft when `text` is blank. Whether
    /// anything changed.
    pub fn keep(&mut self, session: SessionId, text: &str) -> bool {
        match kept(text) {
            Some(text) if self.0.get(&session).is_some_and(|old| old == text) => false,
            Some(text) => {
                self.0.insert(session, text.to_owned());
                true
            }
            None => self.0.remove(&session).is_some(),
        }
    }

    /// `session`'s draft, if it has one.
    pub fn get(&self, session: SessionId) -> Option<&str> {
        self.0.get(&session).map(String::as_str)
    }
}

/// Opening or starting another session takes a moment: the box shows the other session's
/// draft at once, and the switch lands later. What was typed in between stays with the session
/// you went to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Switch {
    /// What the box held in the session you left: its draft.
    pub left: String,
    /// What the box was given to show for the session you went to.
    pub shown: String,
}

impl Switch {
    /// The draft of the session you went to, once it has opened with `target` as its kept
    /// draft and the box holds `now`. `shown_yet`: the box already showed [`Switch::shown`]
    /// (otherwise it still held [`Switch::left`]). What was typed after it stays; if what it
    /// showed was edited, the box is kept as it is.
    pub fn draft(&self, shown_yet: bool, now: &str, target: &str) -> String {
        let base = if shown_yet { &self.shown } else { &self.left };
        match now.strip_prefix(base.as_str()) {
            Some(typed) => format!("{target}{typed}"),
            None => now.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_while_a_session_opens_stays_with_it() {
        let switch = Switch { left: "old draft".into(), shown: String::new() };
        assert_eq!(switch.draft(true, "hello", ""), "hello", "the box was cleared at once");
        assert_eq!(switch.draft(false, "old drafthello", ""), "hello", "the box still showed the old draft");
        assert_eq!(switch.draft(true, "", "kept"), "kept", "nothing typed: the session's own draft");
        let open = Switch { left: "a".into(), shown: "b".into() };
        assert_eq!(open.draft(true, "b!", "b"), "b!");
        assert_eq!(open.draft(true, "x", "b"), "x", "an edit of what was shown is kept");
    }

    #[test]
    fn each_session_has_its_own_draft() {
        let mut drafts = Drafts::default();
        assert!(drafts.keep(SessionId(1), "first"));
        assert!(drafts.keep(SessionId(2), "second"));
        assert_eq!((drafts.get(SessionId(1)), drafts.get(SessionId(2)), drafts.get(SessionId(3))), (Some("first"), Some("second"), None));
    }

    #[test]
    fn a_blank_draft_is_forgotten_and_a_same_one_changes_nothing() {
        let mut drafts = Drafts::default();
        assert!(!drafts.keep(SessionId(1), "  \n"), "nothing to forget");
        drafts.keep(SessionId(1), "hello");
        assert!(!drafts.keep(SessionId(1), "hello"));
        assert!(drafts.keep(SessionId(1), "  "));
        assert_eq!(drafts.get(SessionId(1)), None);
    }

    #[test]
    fn a_huge_draft_is_cut_at_a_character() {
        let mut drafts = Drafts::default();
        drafts.keep(SessionId(1), &"é".repeat(MAX_BYTES));
        let text = drafts.get(SessionId(1)).unwrap_or_default();
        assert!(text.len() <= MAX_BYTES && text.chars().all(|c| c == 'é'));
    }
}
