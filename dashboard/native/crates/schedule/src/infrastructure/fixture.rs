//! The design's sample (`--sample`): the four tasks and their runs on the "Flashboard ·
//! Scheduled tasks" canvas, on Friday 11 December 2026 at 9:40 AM. Nothing runs for real.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{NaiveDateTime, Weekday};

use crate::application::ports::{Clock, Folders, Progress, Report, Runner, Saved};
use crate::application::scheduler::SchedulePorts;
use crate::domain::run::{Outcome, Run, RunId, Skip};
use crate::domain::task::{May, Task, TaskId, TellYou};
use crate::domain::when::{At, Interval, When};

use super::store::MemoryTasks;

/// The design's moment.
pub const NOW: &str = "2026-12-11 09:40";

fn at(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap_or_default()
}

fn task(id: u64, name: &str, prompt: &str, when: When, folder: &str, may: May, last_due: &str) -> Task {
    Task { id: TaskId(id), name: name.into(), prompt: prompt.into(), when, folder: folder.into(), may, tell: TellYou::NeedsMeOrFails, catch_up: true, paused: false, created: at("2026-11-20 10:00"), last_due: Some(at(last_due)) }
}

fn run(id: u64, task: u64, due: &str, took_secs: i64, outcome: Outcome, provider: &str) -> Run {
    let started = at(due);
    let ended = (!outcome.is_live()).then(|| started + chrono::Duration::seconds(took_secs));
    Run { id: RunId(id), task: TaskId(task), due: started, started: Some(started), ended, outcome, provider: Some(provider.into()), session: None }
}

fn done(words: &str) -> Outcome {
    Outcome::Done { words: words.into() }
}

/// The tasks and runs the frames draw.
pub fn saved() -> Saved {
    let hours = |h: u8, m: u8| At::new(h, m).unwrap_or(At::new(0, 0).unwrap_or_else(|| unreachable!()));
    let tasks = vec![
        task(1, "Nightly dependency bump", "Update patch and minor dependencies in Cargo.toml and dashboard/package.json. Run scripts/check.sh. If it passes, open a pull request titled “Nightly dependency bump”. If it fails, leave the branch and tell me which update broke what.", When::Daily(hours(2, 0)), "~/src/jev-switch", May::Auto, "2026-12-11 02:00"),
        task(2, "Morning triage", "Read new GitHub issues and failing CI on main since yesterday. Label them, and write me a short list of what needs me today.", When::Weekdays(hours(8, 30)), "~/src/jev-switch", May::Plan, "2026-12-11 08:30"),
        task(3, "Changelog draft", "Draft this week's CHANGELOG entries from the commits merged to main since last Friday. Follow docs/changelog-guide.md. Commit to a branch and push it.", When::Weekly { day: Weekday::Fri, at: hours(9, 0) }, "~/src/jev-switch", May::Edit, "2026-12-11 09:00"),
        Task { paused: true, ..task(4, "Flaky test hunt", "Run the usage-io tests ten times. If any fail sometimes, find out why and fix it.", When::Every(Interval::minutes(360).unwrap_or_else(|| unreachable!())), "~/src/usage-io", May::Edit, "2026-12-08 18:00") },
    ];
    let runs = vec![
        run(1, 1, "2026-12-07 02:00", 451, done("Opened PR #58, merged"), "Claude"),
        Run { started: Some(at("2026-12-08 09:12")), ended: Some(at("2026-12-08 09:17")), ..run(2, 1, "2026-12-08 02:00", 303, done("Updated 3 crates, checks pass"), "Claude") },
        run(3, 1, "2026-12-09 02:00", 580, Outcome::Failed { words: "Checks failed after tokio 1.55".into() }, "Codex"),
        run(4, 1, "2026-12-10 02:00", 48, done("Nothing to update"), "Claude"),
        run(5, 1, "2026-12-11 02:00", 372, done("Opened PR #61, checks pass"), "Codex"),
        run(6, 2, "2026-12-11 08:30", 240, done("2 issues need you"), "Claude"),
        run(7, 3, "2026-11-27 09:00", 227, done("Opened PR #52, merged"), "Codex"),
        run(8, 3, "2026-12-04 09:00", 242, done("Opened PR #57, merged"), "Claude"),
        run(9, 3, "2026-12-11 09:00", 0, Outcome::Waiting { what: "git push -u origin chore/changelog-draft".into() }, "Claude"),
        run(10, 4, "2026-12-08 18:00", 610, Outcome::Failed { words: "2 tests still fail".into() }, "Codex"),
        Run { started: None, ended: Some(at("2026-12-09 00:00")), ..run(11, 4, "2026-12-09 00:00", 0, Outcome::Skipped(Skip::MissedWhileClosed), "Codex") },
    ];
    Saved { tasks, runs }
}

/// The design's clock: stopped at [`NOW`].
pub struct DesignClock;

impl Clock for DesignClock {
    fn now(&self) -> NaiveDateTime {
        at(NOW)
    }

    /// The sample never wakes for a run: a day stands for "later".
    fn until(&self, _: NaiveDateTime) -> std::time::Duration {
        std::time::Duration::from_secs(86_400)
    }
}

/// Every folder is there.
pub struct DesignFolders;

impl Folders for DesignFolders {
    fn exists(&self, _: &str) -> bool {
        true
    }
}

/// A runner that starts nothing for real: a run stays running, and answering it lets it go on.
#[derive(Default)]
pub struct DesignRunner {
    started: Cell<usize>,
}

impl Runner for DesignRunner {
    fn start(&self, run: RunId, _: &Task, report: Arc<dyn Report>) {
        self.started.set(self.started.get() + 1);
        report.report(run, Progress { outcome: Outcome::Running, provider: Some("Claude".into()), session: None });
    }

    fn decide(&self, _: RunId, _: bool) -> bool {
        true
    }

    /// The sample's waiting run is the design's, so every run is held.
    fn holds(&self, _: RunId) -> bool {
        true
    }
}

/// The sample's ports.
pub fn ports() -> SchedulePorts {
    SchedulePorts { store: Rc::new(MemoryTasks::new(saved())), clock: Rc::new(DesignClock), folders: Rc::new(DesignFolders), runner: Rc::new(DesignRunner::default()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::scheduler::Scheduler;
    use crate::domain::rules::Entry;

    struct Nobody;
    impl Report for Nobody {
        fn report(&self, _: RunId, _: Progress) {}
    }

    #[test]
    fn the_sample_is_the_design() {
        let mut s = Scheduler::new(ports());
        assert_eq!(s.tasks().len(), 4);
        let report: Arc<dyn Report> = Arc::new(Nobody);
        // Nothing is due at 9:40 on the design's Friday.
        assert_eq!(s.tick(&report), Some(at("2026-12-12 02:00")));
        assert_eq!(s.entry(), Entry::Waiting(1));
    }
}
