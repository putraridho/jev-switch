//! The scheduler: the root of the tasks aggregate. It decides, at each wake, which runs start
//! or are skipped (`domain::rules::plan`), starts them through the runner, takes the runner's
//! progress, and keeps everything saved.

use std::rc::Rc;
use std::sync::Arc;

use chrono::NaiveDateTime;

use super::ports::{Clock, Folders, Progress, Report, Runner, Saved, TaskStore};
use crate::domain::rules::{self, Entry, Plan};
use crate::domain::run::{Outcome, Run, RunId, Skip};
use crate::domain::task::{Draft, DraftError, Task, TaskId};

/// How many runs of each task are kept (the detail lists the newest).
pub const KEPT_RUNS: usize = 50;

/// What a run left behind when Flashboard quit under it.
const QUIT_WORDS: &str = "Stopped: Flashboard quit while it ran";

/// Every port the scheduler uses.
pub struct SchedulePorts {
    /// Saved tasks and runs.
    pub store: Rc<dyn TaskStore>,
    /// Local time.
    pub clock: Rc<dyn Clock>,
    /// Whether a folder is there.
    pub folders: Rc<dyn Folders>,
    /// Running a prompt.
    pub runner: Rc<dyn Runner>,
}

/// Why `run_now` started nothing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NotStarted {
    /// No such task.
    NoTask,
    /// Its last run is still going or waiting for you.
    Busy,
    /// Its folder isn't there.
    FolderGone,
}

/// The scheduler.
pub struct Scheduler {
    ports: SchedulePorts,
    saved: Saved,
}

impl Scheduler {
    /// The scheduler over what `ports.store` kept. A run saved as going that the runner
    /// doesn't hold (its agent went when Flashboard quit) is recorded as stopped.
    pub fn new(ports: SchedulePorts) -> Self {
        let mut saved = ports.store.load();
        let now = ports.clock.now();
        let mut stale = false;
        for run in saved.runs.iter_mut().filter(|r| r.outcome.is_live() && !ports.runner.holds(r.id)) {
            run.outcome = Outcome::Failed { words: QUIT_WORDS.to_owned() };
            run.ended = Some(now);
            stale = true;
        }
        let scheduler = Self { ports, saved };
        if stale {
            scheduler.save();
        }
        scheduler
    }

    /// Every task, in the order they were made.
    pub fn tasks(&self) -> &[Task] {
        &self.saved.tasks
    }

    /// Every run kept, oldest first.
    pub fn runs(&self) -> &[Run] {
        &self.saved.runs
    }

    /// `id`'s task.
    pub fn task(&self, id: TaskId) -> Option<&Task> {
        self.saved.tasks.iter().find(|t| t.id == id)
    }

    /// The time now.
    pub fn now(&self) -> NaiveDateTime {
        self.ports.clock.now()
    }

    /// How long until `t`.
    pub fn until(&self, t: NaiveDateTime) -> std::time::Duration {
        self.ports.clock.until(t)
    }

    /// What the Scheduled entry shows.
    pub fn entry(&self) -> Entry {
        rules::entry(&self.saved.tasks, &self.saved.runs)
    }

    /// Starts or skips every task that is due now, and returns when to look again (`None`:
    /// nothing is scheduled).
    pub fn tick(&mut self, report: &Arc<dyn Report>) -> Option<NaiveDateTime> {
        let now = self.now();
        let plans: Vec<(TaskId, Plan)> = self.saved.tasks.iter().map(|t| (t.id, rules::plan(t, &self.saved.runs, now))).collect();
        let mut changed = false;
        for (id, plan) in plans {
            match plan {
                Plan::Wait { .. } => {}
                Plan::Skip { due, why } => {
                    self.set_last_due(id, due);
                    self.push_run(id, due, None, Outcome::Skipped(why));
                    changed = true;
                }
                Plan::Start { due } => {
                    self.set_last_due(id, due);
                    // A missing folder pauses the task rather than failing every run.
                    match self.start(id, due, now, report) {
                        Ok(()) | Err(NotStarted::Busy | NotStarted::NoTask) => {}
                        Err(NotStarted::FolderGone) => {
                            self.push_run(id, due, None, Outcome::Skipped(Skip::FolderGone));
                        }
                    }
                    changed = true;
                }
            }
        }
        if changed {
            self.save();
        }
        rules::next_wake(&self.saved.tasks)
    }

    /// Starts `id` now, outside its schedule ("Run now"); its schedule is unchanged.
    pub fn run_now(&mut self, id: TaskId, report: &Arc<dyn Report>) -> Result<RunId, NotStarted> {
        let now = self.now();
        self.start(id, now, now, report)?;
        self.save();
        Ok(self.saved.runs.last().map(|r| r.id).unwrap_or(RunId(0)))
    }

    fn start(&mut self, id: TaskId, due: NaiveDateTime, now: NaiveDateTime, report: &Arc<dyn Report>) -> Result<(), NotStarted> {
        let task = self.task(id).cloned().ok_or(NotStarted::NoTask)?;
        if self.saved.runs.iter().any(|r| r.task == id && r.outcome.is_live()) {
            return Err(NotStarted::Busy);
        }
        if !self.ports.folders.exists(&task.folder) {
            if let Some(t) = self.task_mut(id) {
                t.paused = true;
            }
            return Err(NotStarted::FolderGone);
        }
        let run = self.push_run(id, due, Some(now), Outcome::Running);
        self.ports.runner.start(run, &task, Arc::clone(report));
        Ok(())
    }

    /// Takes a runner's progress for `run`. Returns the run when it just reached an outcome
    /// its task tells you about (for the notice).
    pub fn report(&mut self, run: RunId, progress: Progress) -> Option<(Task, Run)> {
        let now = self.now();
        let r = self.saved.runs.iter_mut().find(|r| r.id == run)?;
        let was = r.outcome.tone();
        let ended = !progress.outcome.is_live();
        r.outcome = progress.outcome;
        r.provider = progress.provider.or(r.provider.take());
        r.session = progress.session.or(r.session.take());
        if ended && r.ended.is_none() {
            r.ended = Some(now);
        }
        let r = r.clone();
        self.save();
        let task = self.task(r.task)?.clone();
        let tell = match (&r.outcome, task.tell) {
            (_, crate::domain::task::TellYou::Never) => false,
            (Outcome::Waiting { .. } | Outcome::Failed { .. }, _) => true,
            (Outcome::Done { .. }, crate::domain::task::TellYou::EveryRun) => true,
            _ => false,
        };
        (tell && r.outcome.tone() != was).then_some((task, r))
    }

    /// Answers what `run` waits for.
    pub fn decide(&mut self, run: RunId, allow: bool) -> bool {
        self.ports.runner.decide(run, allow)
    }

    /// Makes a task from `draft`.
    pub fn add(&mut self, draft: Draft) -> Result<TaskId, DraftError> {
        let id = TaskId(self.saved.tasks.iter().map(|t| t.id.0).max().unwrap_or(0) + 1);
        let task = draft.into_task(id, self.now())?;
        self.saved.tasks.push(task);
        self.save();
        Ok(id)
    }

    /// Changes `id` to `draft`, keeping its history and its place in the schedule.
    pub fn edit(&mut self, id: TaskId, draft: Draft) -> Result<(), DraftError> {
        let now = self.now();
        let Some(old) = self.task(id).cloned() else { return Ok(()) };
        let mut task = draft.into_task(id, now)?;
        task.paused = old.paused;
        // A new schedule counts from now, so an edit never fires a run at once.
        task.last_due = if task.when == old.when { old.last_due } else { Some(now) };
        task.created = old.created;
        if let Some(t) = self.task_mut(id) {
            *t = task;
        }
        self.save();
        Ok(())
    }

    /// Pauses `id` or resumes it. Resuming counts the schedule from now: nothing missed while
    /// paused runs.
    pub fn set_paused(&mut self, id: TaskId, paused: bool) {
        let now = self.now();
        if let Some(t) = self.task_mut(id) {
            if t.paused && !paused {
                t.last_due = Some(now);
            }
            t.paused = paused;
        }
        self.save();
    }

    /// Deletes `id` and its runs' records (the sessions stay in Chat).
    pub fn delete(&mut self, id: TaskId) {
        self.saved.tasks.retain(|t| t.id != id);
        self.saved.runs.retain(|r| r.task != id);
        self.save();
    }

    fn task_mut(&mut self, id: TaskId) -> Option<&mut Task> {
        self.saved.tasks.iter_mut().find(|t| t.id == id)
    }

    fn set_last_due(&mut self, id: TaskId, due: NaiveDateTime) {
        if let Some(t) = self.task_mut(id) {
            t.last_due = Some(due);
        }
    }

    fn push_run(&mut self, task: TaskId, due: NaiveDateTime, started: Option<NaiveDateTime>, outcome: Outcome) -> RunId {
        let id = RunId(self.saved.runs.iter().map(|r| r.id.0).max().unwrap_or(0) + 1);
        let ended = (!outcome.is_live()).then(|| started.unwrap_or(due));
        self.saved.runs.push(Run { id, task, due, started, ended, outcome, provider: None, session: None });
        let mine = self.saved.runs.iter().filter(|r| r.task == task).count();
        if mine > KEPT_RUNS {
            if let Some(oldest) = self.saved.runs.iter().position(|r| r.task == task && !r.outcome.is_live()) {
                self.saved.runs.remove(oldest);
            }
        }
        id
    }

    fn save(&self) {
        self.ports.store.save(&self.saved);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::domain::task::{May, TellYou};
    use crate::domain::when::{At, When};

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[derive(Default)]
    struct Store(RefCell<Saved>, Cell<usize>);
    impl TaskStore for Store {
        fn load(&self) -> Saved {
            self.0.borrow().clone()
        }
        fn save(&self, saved: &Saved) {
            *self.0.borrow_mut() = saved.clone();
            self.1.set(self.1.get() + 1);
        }
    }
    struct Fixed(Cell<NaiveDateTime>);
    impl Clock for Fixed {
        fn now(&self) -> NaiveDateTime {
            self.0.get()
        }
        fn until(&self, _: NaiveDateTime) -> std::time::Duration {
            std::time::Duration::ZERO
        }
    }
    struct Disk(bool);
    impl Folders for Disk {
        fn exists(&self, _: &str) -> bool {
            self.0
        }
    }
    #[derive(Default)]
    struct Starts(RefCell<Vec<RunId>>, RefCell<Vec<(RunId, bool)>>);
    impl Runner for Starts {
        fn start(&self, run: RunId, _: &Task, _: Arc<dyn Report>) {
            self.0.borrow_mut().push(run);
        }
        fn decide(&self, run: RunId, allow: bool) -> bool {
            self.1.borrow_mut().push((run, allow));
            true
        }
        fn holds(&self, run: RunId) -> bool {
            self.0.borrow().contains(&run)
        }
    }
    struct Nobody;
    impl Report for Nobody {
        fn report(&self, _: RunId, _: Progress) {}
    }

    fn draft() -> Draft {
        Draft { name: "Nightly dependency bump".into(), prompt: "Update".into(), when: When::Daily(At::new(2, 0).unwrap()), folder: "~/src/jev-switch".into(), may: May::Auto, tell: TellYou::NeedsMeOrFails, catch_up: true }
    }

    fn scheduler(saved: Saved, now: &str, folder: bool) -> (Scheduler, Rc<Starts>, Rc<Fixed>, Rc<Store>) {
        let store = Rc::new(Store(RefCell::new(saved), Cell::new(0)));
        let clock = Rc::new(Fixed(Cell::new(at(now))));
        let runner = Rc::new(Starts::default());
        let s = Scheduler::new(SchedulePorts { store: store.clone(), clock: clock.clone(), folders: Rc::new(Disk(folder)), runner: runner.clone() });
        (s, runner, clock, store)
    }

    #[test]
    fn a_due_task_starts_once_and_is_saved() {
        let (mut s, runner, clock, store) = scheduler(Saved::default(), "2026-12-10 12:00", true);
        let report: Arc<dyn Report> = Arc::new(Nobody);
        let id = s.add(draft()).unwrap();
        assert_eq!(s.tick(&report), Some(at("2026-12-11 02:00")));
        assert!(runner.0.borrow().is_empty());
        clock.0.set(at("2026-12-11 02:00"));
        assert_eq!(s.tick(&report), Some(at("2026-12-12 02:00")));
        assert_eq!(runner.0.borrow().len(), 1);
        assert_eq!(s.task(id).unwrap().last_due, Some(at("2026-12-11 02:00")));
        // Looking again at the same minute starts nothing more.
        s.tick(&report);
        assert_eq!(runner.0.borrow().len(), 1);
        assert_eq!(store.0.borrow().runs.len(), 1);
        assert_eq!(s.entry(), Entry::Running);
    }

    #[test]
    fn progress_ends_a_run_and_says_when_to_tell_you() {
        let (mut s, runner, clock, _) = scheduler(Saved::default(), "2026-12-11 02:00", true);
        let report: Arc<dyn Report> = Arc::new(Nobody);
        let id = s.add(draft()).unwrap();
        let run = s.run_now(id, &report).unwrap();
        assert_eq!(runner.0.borrow().as_slice(), &[run]);
        assert_eq!(s.run_now(id, &report), Err(NotStarted::Busy));
        let waiting = Progress { outcome: Outcome::Waiting { what: "git push".into() }, provider: Some("Claude".into()), session: Some("/s/1.json".into()) };
        assert!(s.report(run, waiting.clone()).is_some());
        // The same state again is not a second notice.
        assert!(s.report(run, waiting).is_none());
        assert_eq!(s.entry(), Entry::Waiting(1));
        assert!(s.decide(run, true));
        clock.0.set(at("2026-12-11 02:06"));
        let done = Progress { outcome: Outcome::Done { words: "Opened PR #61".into() }, provider: None, session: None };
        // Done is quiet when the task tells you only about trouble.
        assert!(s.report(run, done).is_none());
        let r = s.runs().last().unwrap();
        assert_eq!(r.took().as_deref(), Some("6m 00s"));
        assert_eq!(r.provider.as_deref(), Some("Claude"));
        assert_eq!(r.session.as_deref(), Some("/s/1.json"));
    }

    #[test]
    fn a_missing_folder_pauses_the_task() {
        let (mut s, runner, clock, _) = scheduler(Saved::default(), "2026-12-10 12:00", false);
        let report: Arc<dyn Report> = Arc::new(Nobody);
        let id = s.add(draft()).unwrap();
        clock.0.set(at("2026-12-11 02:00"));
        assert_eq!(s.tick(&report), None);
        assert!(runner.0.borrow().is_empty());
        assert!(s.task(id).unwrap().paused);
        assert_eq!(s.runs().last().unwrap().outcome, Outcome::Skipped(Skip::FolderGone));
    }

    #[test]
    fn runs_left_going_at_quit_are_stopped_on_start() {
        let task = draft().into_task(TaskId(1), at("2026-12-01 12:00")).unwrap();
        let run = Run { id: RunId(1), task: TaskId(1), due: at("2026-12-10 02:00"), started: Some(at("2026-12-10 02:00")), ended: None, outcome: Outcome::Running, provider: None, session: None };
        let (s, _, _, store) = scheduler(Saved { tasks: vec![task], runs: vec![run] }, "2026-12-11 09:00", true);
        assert_eq!(s.runs()[0].outcome, Outcome::Failed { words: QUIT_WORDS.into() });
        assert_eq!(store.1.get(), 1);
    }

    #[test]
    fn edits_pauses_and_deletes() {
        let (mut s, runner, clock, _) = scheduler(Saved::default(), "2026-12-10 12:00", true);
        let report: Arc<dyn Report> = Arc::new(Nobody);
        let id = s.add(draft()).unwrap();
        s.set_paused(id, true);
        clock.0.set(at("2026-12-13 09:00"));
        assert_eq!(s.tick(&report), None);
        // Resuming doesn't run what was missed while paused.
        s.set_paused(id, false);
        s.tick(&report);
        assert!(runner.0.borrow().is_empty());
        assert_eq!(s.task(id).unwrap().next_due(), Some(at("2026-12-14 02:00")));
        // A new schedule counts from now.
        s.edit(id, Draft { when: When::Hourly { minute: 0 }, ..draft() }).unwrap();
        assert_eq!(s.task(id).unwrap().next_due(), Some(at("2026-12-13 10:00")));
        assert_eq!(s.edit(id, Draft { prompt: "".into(), ..draft() }), Err(DraftError::NoPrompt));
        s.delete(id);
        assert!(s.tasks().is_empty());
        assert_eq!(s.entry(), Entry::Empty);
    }
}
