//! The shape of a turn as the rail's "This turn" constellation draws it: phases left to
//! right, each holding marks (a family and how many steps it covers), plus the three lines
//! under it (Time, Steps, Plan). Pure data; the adapter fills it from the turn's steps.

use std::sync::Arc;

use super::transcript::{elapsed, CommandState, Outcome, Reading, Reply, ReplyState, Step, Text};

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

/// The plan line of a turn whose share of the plan was not reported.
pub const NO_PLAN: &str = "—";

/// The most characters a phase's name takes from a command or a file.
const NAME_CHARS: usize = 28;

fn short(text: &str) -> String {
    // A caption is one line: a multi-line command reads as its words with single spaces.
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut name: String = flat.chars().take(NAME_CHARS).collect();
    if flat.chars().count() > NAME_CHARS {
        name.push('…');
    }
    name
}

/// What the agent was reading, for a phase's name: "Reading 3 files", "Searching", "Looking
/// around".
fn reading_name(reading: &Reading) -> String {
    match (reading.files, reading.searches) {
        (0, 0) => "Looking around".to_owned(),
        (0, _) => "Searching".to_owned(),
        (1, _) => "Reading 1 file".to_owned(),
        (files, _) => format!("Reading {files} files"),
    }
}

/// The marks of a reading: its looks, the commands that failed, the file being read now.
fn reading_marks(reading: &Reading, live: bool) -> Vec<Mark> {
    let failed = reading.failed;
    let running = u32::from(live && reading.reading > 0);
    let looks = (reading.files + reading.searches + reading.commands).saturating_sub(failed + running);
    [(Family::Look, looks), (Family::Failed, failed), (Family::Running, running)].into_iter().filter(|(_, steps)| *steps > 0).map(|(family, steps)| Mark { family, steps }).collect()
}

impl TurnShape {
    /// The shape of the turn `reply` is: one phase for each reading, edit and command in
    /// order, with the time it took and what it did. `None` while it has done nothing to
    /// draw (a reply with no steps beyond the route).
    pub fn of(reply: &Reply) -> Option<Self> {
        let live = matches!(reply.state, ReplyState::Streaming { .. });
        let (mut read, mut edited, mut ran, mut searched) = (0_u32, 0_u32, 0_u32, 0_u32);
        let mut phases = Vec::new();
        for step in &reply.steps {
            match step {
                Step::Route(_) | Step::Failover { .. } | Step::Reroute(_) | Step::ToolWaiting { .. } => {}
                Step::Read(reading) => {
                    read += reading.files;
                    searched += reading.searches;
                    ran += reading.commands;
                    // A reading that has counted nothing yet has no mark to draw.
                    let marks = reading_marks(reading, live);
                    if !marks.is_empty() {
                        phases.push(Phase { name: reading_name(reading).into(), marks });
                    }
                }
                Step::Edit { path, .. } | Step::EditWaiting { path } => {
                    edited += 1;
                    let file = path.rsplit('/').next().unwrap_or(path);
                    phases.push(Phase { name: format!("Editing {}", short(file)).into(), marks: vec![Mark { family: Family::Write, steps: 1 }] });
                }
                Step::Run(command) => {
                    ran += 1;
                    let family = match command.state {
                        CommandState::Running | CommandState::WaitingForYou => Family::Running,
                        CommandState::Exited { code, .. } if code != 0 => Family::Failed,
                        CommandState::Exited { .. } | CommandState::Stopped | CommandState::NotRun => Family::Act,
                    };
                    phases.push(Phase { name: format!("Running {}", short(&command.line)).into(), marks: vec![Mark { family, steps: 1 }] });
                }
            }
        }
        if phases.is_empty() {
            return None;
        }
        let (time, plan) = match &reply.state {
            ReplyState::Streaming { elapsed: took, .. } => (elapsed(*took), None),
            ReplyState::Done(Outcome::Answered { worked, plan, .. }) => (elapsed(*worked), plan.as_ref()),
            ReplyState::Done(Outcome::Failed { worked, .. } | Outcome::Stopped { worked }) => (elapsed(*worked), None),
            ReplyState::Done(_) => (String::new(), None),
        };
        let counts: Vec<String> = [("read", read), ("edited", edited), ("ran", ran), ("search", searched)]
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(word, count)| format!("{word} {count}"))
            .collect();
        Some(Self {
            phases,
            live,
            time: time.into(),
            steps: counts.join(" · ").into(),
            plan: plan.map_or_else(|| NO_PLAN.to_owned(), |plan| format!("+{}% of {} {}", plan.percent, plan.provider, plan.window)).into(),
        })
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
    use std::time::Duration;

    use super::*;
    use crate::domain::transcript::{Command, Noun};

    #[test]
    fn a_multi_line_command_names_its_phase_on_one_line() {
        assert_eq!(short("cd app &&\n  cargo test\tall"), "cd app && cargo test all");
        assert!(!short(&"echo hi\n".repeat(20)).contains('\n'));
    }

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

    fn reply(steps: Vec<Step>, state: ReplyState) -> Reply {
        Reply { provider: "Claude".into(), model: "".into(), at: Default::default(), steps, body: String::new(), state, suggestions: Vec::new(), thoughts: Vec::new() }
    }

    fn run(line: &str, state: CommandState) -> Step {
        Step::Run(Command { line: line.into(), state })
    }

    fn done(worked: u64) -> ReplyState {
        ReplyState::Done(Outcome::Answered { worked: Duration::from_secs(worked), plan: None, thoughts: 0 })
    }

    #[test]
    fn a_turn_is_a_phase_for_each_step_in_order() {
        let ok = CommandState::Exited { code: 0, took: Duration::ZERO };
        let bad = CommandState::Exited { code: 2, took: Duration::ZERO };
        let steps = vec![
            Step::Route(crate::domain::transcript::Route { provider: "Claude".into(), model: "".into(), why: "".into() }),
            Step::Read(Reading { files: 3, searches: 1, commands: 1, reading: 0, failed: 1, noun: Noun::File }),
            Step::Edit { path: "src/screens/Settings.svelte".into(), added: 2, removed: 0 },
            run("pnpm test --filter settings", ok),
            run("pnpm build", bad),
        ];
        let shape = TurnShape::of(&reply(steps, done(184))).expect("a shape");
        let names: Vec<&str> = shape.phases.iter().map(|p| &*p.name).collect();
        assert_eq!(names, ["Reading 3 files", "Editing Settings.svelte", "Running pnpm test --filter settings", "Running pnpm build"]);
        let m = |family, steps| Mark { family, steps };
        assert_eq!(shape.phases[0].marks, [m(Family::Look, 4), m(Family::Failed, 1)]);
        assert_eq!(shape.phases[1].marks, [m(Family::Write, 1)]);
        assert_eq!(shape.phases[2].marks, [m(Family::Act, 1)]);
        assert_eq!(shape.phases[3].marks, [m(Family::Failed, 1)]);
        assert!(!shape.live);
        assert_eq!(&*shape.time, "3m 04s");
        assert_eq!(&*shape.steps, "read 3 · edited 1 · ran 3 · search 1");
        assert_eq!(&*shape.plan, NO_PLAN);
    }

    #[test]
    fn a_reading_that_counted_nothing_is_no_phase() {
        // A reading stopped before it counted a file: no mark, so no phase (an empty phase
        // crashed the scene in 1.0.1).
        let empty = Step::Read(Reading { files: 0, searches: 0, commands: 0, reading: 1, failed: 0, noun: Noun::File });
        let steps = vec![empty, run("ls", CommandState::Exited { code: 0, took: Duration::ZERO })];
        let shape = TurnShape::of(&reply(steps, done(3))).expect("a shape");
        assert_eq!(shape.phases.iter().map(|p| &*p.name).collect::<Vec<_>>(), ["Running ls"]);
        assert!(shape.phases.iter().all(|p| !p.marks.is_empty()));
        // A reading just started in a live turn, nothing counted or open yet.
        let started = Step::Read(Reading { files: 0, searches: 0, commands: 0, reading: 0, failed: 0, noun: Noun::File });
        let live = ReplyState::Streaming { thought: None, elapsed: Duration::from_secs(1) };
        assert!(TurnShape::of(&reply(vec![started], live)).is_none());
    }

    #[test]
    fn a_running_turn_has_one_mark_with_the_halo() {
        let steps = vec![Step::Read(Reading { files: 2, searches: 0, commands: 0, reading: 1, failed: 0, noun: Noun::File }), run("sleep 30", CommandState::Running)];
        let shape = TurnShape::of(&reply(steps, ReplyState::Streaming { thought: None, elapsed: Duration::from_secs(9) })).expect("a shape");
        assert!(shape.live);
        assert_eq!(shape.marks().filter(|(_, m)| m.family == Family::Running).count(), 2);
        assert_eq!(shape.phases[0].marks, [Mark { family: Family::Look, steps: 1 }, Mark { family: Family::Running, steps: 1 }]);
        assert_eq!(&*shape.time, "9s");
    }

    #[test]
    fn a_turn_with_no_steps_has_no_shape_and_a_share_of_the_plan_is_named() {
        assert_eq!(TurnShape::of(&reply(Vec::new(), done(5))), None);
        let plan = crate::domain::transcript::PlanShare { percent: 2, provider: "Codex".into(), window: "5-hour".into() };
        let state = ReplyState::Done(Outcome::Answered { worked: Duration::from_secs(1), plan: Some(plan), thoughts: 0 });
        let shape = TurnShape::of(&reply(vec![run("ls", CommandState::Stopped)], state)).expect("a shape");
        assert_eq!(&*shape.plan, "+2% of Codex 5-hour");
        assert_eq!(shape.phases[0].marks[0].family, Family::Act);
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
