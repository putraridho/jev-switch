//! Each session's permission mode: a mode chosen in one session stays with that session, so
//! opening another shows (and runs in) its own; a session nobody chose one in runs in the
//! standing mode.

use std::collections::HashMap;

use crate::application::ports::Mode;
use crate::domain::sessions::SessionId;

/// The modes chosen per session, over the standing one.
#[derive(Clone, Debug, Default)]
pub struct Modes {
    standing: Mode,
    chosen: HashMap<SessionId, Mode>,
}

impl Modes {
    /// No session has chosen yet; each runs in `standing`.
    pub fn new(standing: Mode) -> Self {
        Self { standing, chosen: HashMap::new() }
    }

    /// The mode `session` runs in.
    pub fn of(&self, session: SessionId) -> Mode {
        self.chosen.get(&session).copied().unwrap_or(self.standing)
    }

    /// `session` runs in `mode` from now on; the others keep theirs.
    pub fn choose(&mut self, session: SessionId, mode: Mode) {
        self.chosen.insert(session, mode);
    }

    /// A session's first save gave it the identity `to` in place of `from`: its mode goes with it.
    pub fn renamed(&mut self, from: SessionId, to: SessionId) {
        if let Some(mode) = self.chosen.remove(&from) {
            self.chosen.insert(to, mode);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mode_chosen_in_one_session_stays_there() {
        let (a, b, saved) = (SessionId(1), SessionId(2), SessionId(3));
        let mut modes = Modes::new(Mode::Edit);
        assert_eq!(modes.of(a), Mode::Edit);
        modes.choose(a, Mode::Plan);
        assert_eq!(modes.of(a), Mode::Plan);
        assert_eq!(modes.of(b), Mode::Edit, "another session keeps the standing mode");
        modes.choose(b, Mode::Auto);
        modes.renamed(a, saved);
        assert_eq!(modes.of(saved), Mode::Plan, "a first save keeps the mode");
        assert_eq!(modes.of(a), Mode::Edit);
        assert_eq!(modes.of(b), Mode::Auto);
        modes.renamed(SessionId(9), a);
        assert_eq!(modes.of(a), Mode::Edit, "renaming a session that chose nothing changes nothing");
    }

    #[test]
    fn shift_tab_walks_the_modes_in_the_composer_order() {
        assert_eq!(Mode::ALL.map(Mode::next), [Mode::Edit, Mode::Plan, Mode::Auto, Mode::Ask]);
        assert!(Mode::ALL.iter().all(|mode| mode.tip().starts_with(mode.label())));
    }
}
