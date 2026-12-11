//! Following the latest output: the transcript follows new turns while you are at its end and
//! lets go when you scroll up to read, with a mark on the jump-to-latest button when
//! something new arrived meanwhile. Where the transcript is scrolled is the list's; this holds
//! the one rule on top of it.

/// Whether something new arrived while the reader was up the page.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Unseen(bool);

impl Unseen {
    /// Notes a moment: `following` says the transcript shows its end, `changed` that the
    /// conversation changed since the last one. Reaching the end clears the mark; a change
    /// while up the page sets it.
    pub fn note(&mut self, following: bool, changed: bool) {
        if following {
            self.0 = false;
        } else if changed {
            self.0 = true;
        }
    }

    /// Another session is shown: it opens at its end, nothing unseen.
    pub fn reset(&mut self) {
        self.0 = false;
    }

    /// Whether the jump button carries its mark.
    pub fn is_set(self) -> bool {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_output_while_up_the_page_is_marked_until_the_end_is_reached() {
        let mut unseen = Unseen::default();
        unseen.note(true, true);
        assert!(!unseen.is_set(), "following: nothing is missed");
        unseen.note(false, false);
        assert!(!unseen.is_set(), "scrolled up, nothing new");
        unseen.note(false, true);
        assert!(unseen.is_set());
        unseen.note(false, false);
        assert!(unseen.is_set(), "the mark stays while the reader is away");
        unseen.note(true, false);
        assert!(!unseen.is_set());
    }

    #[test]
    fn another_session_clears_the_mark() {
        let mut unseen = Unseen::default();
        unseen.note(false, true);
        unseen.reset();
        assert!(!unseen.is_set());
    }
}
