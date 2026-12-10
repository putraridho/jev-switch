//! The shape of a turn as the rail's "This turn" constellation draws it: phases left to
//! right, each holding marks (a family and how many steps it covers), plus the three lines
//! under it (Time, Steps, Plan). Pure data; the adapter fills it from the turn's steps.

use std::sync::Arc;

use super::transcript::Text;

/// What a mark's steps did: the family sets its shape (circle, square, triangle).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Family {
    /// Reading or searching: a circle.
    Look,
    /// Writing a file: a square.
    Write,
    /// Running or calling something: a triangle.
    Act,
    /// A step that failed: a red triangle.
    Failed,
    /// The step running now: the only mark with a halo.
    Running,
}

/// A run of steps of one family.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Mark {
    /// What they did.
    pub family: Family,
    /// How many steps.
    pub steps: u32,
}

/// A phase of the turn ("Reading store.ts"): its steps in marks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Phase {
    /// What it was doing, as the constellation names it.
    pub name: Text,
    /// Its marks, in order.
    pub marks: Vec<Mark>,
}

impl Phase {
    /// All its steps.
    pub fn steps(&self) -> u32 {
        self.marks.iter().map(|m| m.steps).sum()
    }
}

/// A turn's constellation and the lines under it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TurnShape {
    /// The phases, oldest first.
    pub phases: Vec<Phase>,
    /// Whether the turn is still running (its last mark has the halo and "now" is accent).
    pub live: bool,
    /// "3m 04s".
    pub time: Text,
    /// "read 9 · ran 3 · search 1".
    pub steps: Text,
    /// "+2% of Codex 5-hour".
    pub plan: Text,
}

impl TurnShape {
    /// Every mark of every phase, oldest first, with its phase's index.
    pub fn marks(&self) -> impl Iterator<Item = (usize, Mark)> + '_ {
        self.phases.iter().enumerate().flat_map(|(i, p)| p.marks.iter().map(move |&m| (i, m)))
    }

    /// The three lines under the scene: label and value.
    pub fn lines(&self) -> [(&'static str, Text); 3] {
        [("Time", Arc::clone(&self.time)), ("Steps", Arc::clone(&self.steps)), ("Plan", Arc::clone(&self.plan))]
    }
}

/// Words for the scene's labels.
pub fn end_word(live: bool) -> &'static str {
    if live {
        "now"
    } else {
        "end"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape() -> TurnShape {
        let m = |family, steps| Mark { family, steps };
        TurnShape {
            phases: vec![
                Phase { name: "Reading a".into(), marks: vec![m(Family::Look, 3), m(Family::Act, 1)] },
                Phase { name: "Editing b".into(), marks: vec![m(Family::Write, 2)] },
            ],
            live: false,
            time: "1m".into(),
            steps: "read 3".into(),
            plan: "+1%".into(),
        }
    }

    #[test]
    fn phases_count_their_steps_and_marks_are_in_order() {
        let s = shape();
        assert_eq!(s.phases.iter().map(Phase::steps).collect::<Vec<_>>(), [4, 2]);
        assert_eq!(s.marks().map(|(i, m)| (i, m.family)).collect::<Vec<_>>(), [(0, Family::Look), (0, Family::Act), (1, Family::Write)]);
        assert_eq!(s.lines()[1], ("Steps", "read 3".into()));
        assert_eq!([end_word(true), end_word(false)], ["now", "end"]);
    }
}
