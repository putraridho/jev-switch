//! The rules that decide when a run starts, and what the page and its entry say about the
//! tasks: pure functions over tasks, runs and the time now.

use chrono::{Duration, NaiveDateTime};

use super::run::{Outcome, Run, Skip, Tone};
use super::task::{Task, TaskId};

/// A due time older than this when the scheduler looks counts as missed (the app was closed
/// or the computer asleep), not merely a timer firing a little late.
pub const MISSED_AFTER_MINUTES: i64 = 2;

/// The most due times a catch-up walks through (a five-minute interval for a year is far
/// fewer); past it the task simply catches up once from now.
const MAX_WALK: usize = 200_000;

/// What the scheduler does about a task now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Plan {
    /// Nothing is due; the next run is at `next` (`None`: paused, or a schedule that never
    /// fires).
    Wait {
        /// The next due time.
        next: Option<NaiveDateTime>,
    },
    /// Start a run for `due`.
    Start {
        /// The due time it is for (the latest one passed).
        due: NaiveDateTime,
    },
    /// Record `due` as skipped, for `why`.
    Skip {
        /// The due time.
        due: NaiveDateTime,
        /// Why.
        why: Skip,
    },
}

/// What to do about `task` at `now`, given its `runs`. Several due times that passed while
/// Flashboard was closed collapse into one: it runs once (when the task catches up) or is
/// skipped once, never once per missed time. A run still going or waiting for you makes the
/// next one a skip.
pub fn plan(task: &Task, runs: &[Run], now: NaiveDateTime) -> Plan {
    let Some(first) = task.next_due() else { return Plan::Wait { next: None } };
    if first > now {
        return Plan::Wait { next: Some(first) };
    }
    let mut due = first;
    for _ in 0..MAX_WALK {
        match task.when.next(due) {
            Some(next) if next <= now => due = next,
            _ => break,
        }
    }
    let missed = due != first || now - due > Duration::minutes(MISSED_AFTER_MINUTES);
    if runs.iter().any(|r| r.task == task.id && r.outcome.is_live()) {
        return Plan::Skip { due, why: Skip::Overlap };
    }
    if missed && !task.catch_up {
        return Plan::Skip { due, why: Skip::MissedWhileClosed };
    }
    Plan::Start { due }
}

/// The earliest next due time over `tasks`, for the scheduler's one timer.
pub fn next_wake(tasks: &[Task]) -> Option<NaiveDateTime> {
    tasks.iter().filter_map(Task::next_due).min()
}

/// `task`'s runs, newest first.
pub fn runs_of(task: TaskId, runs: &[Run]) -> Vec<&Run> {
    let mut mine: Vec<&Run> = runs.iter().filter(|r| r.task == task).collect();
    mine.sort_by_key(|r| std::cmp::Reverse((r.started.unwrap_or(r.due), r.id)));
    mine
}

/// What the Scheduled entry shows on its right: the most urgent of waiting, failed, running,
/// or the number of tasks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Entry {
    /// "◆ N waiting".
    Waiting(usize),
    /// "✗ N failed": tasks whose last run failed.
    Failed(usize),
    /// "● running".
    Running,
    /// The number of tasks ("4").
    Count(usize),
    /// No tasks: nothing on the right.
    Empty,
}

impl Entry {
    /// Its words, and the tone they are drawn in.
    pub fn words(self) -> Option<(String, Tone)> {
        match self {
            Self::Waiting(n) => Some((format!("◆ {n} waiting"), Tone::Waiting)),
            Self::Failed(n) => Some((format!("✗ {n} failed"), Tone::Failed)),
            Self::Running => Some(("● running".to_owned(), Tone::Running)),
            Self::Count(n) => Some((n.to_string(), Tone::Quiet)),
            Self::Empty => None,
        }
    }
}

/// The entry for `tasks` and their `runs`.
pub fn entry(tasks: &[Task], runs: &[Run]) -> Entry {
    let last: Vec<&Run> = tasks.iter().filter_map(|t| runs_of(t.id, runs).into_iter().find(|r| !matches!(r.outcome, Outcome::Skipped(_)))).collect();
    let count = |f: fn(&Outcome) -> bool| last.iter().filter(|r| f(&r.outcome)).count();
    let waiting = count(|o| matches!(o, Outcome::Waiting { .. }));
    let failed = count(|o| matches!(o, Outcome::Failed { .. }));
    if waiting > 0 {
        Entry::Waiting(waiting)
    } else if failed > 0 {
        Entry::Failed(failed)
    } else if count(|o| matches!(o, Outcome::Running)) > 0 {
        Entry::Running
    } else if tasks.is_empty() {
        Entry::Empty
    } else {
        Entry::Count(tasks.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::run::RunId;
    use crate::domain::task::{May, TellYou};
    use crate::domain::when::{At, When};

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    fn task(last_due: Option<&str>) -> Task {
        Task { id: TaskId(1), name: "Nightly dependency bump".into(), prompt: "Update".into(), when: When::Daily(At::new(2, 0).unwrap()), folder: "~/src/jev-switch".into(), may: May::Auto, tell: TellYou::default(), catch_up: true, paused: false, created: at("2026-12-01 12:00"), last_due: last_due.map(at) }
    }

    fn run(outcome: Outcome) -> Run {
        Run { id: RunId(1), task: TaskId(1), due: at("2026-12-10 02:00"), started: Some(at("2026-12-10 02:00")), ended: None, outcome, provider: None, session: None }
    }

    #[test]
    fn waits_until_due_then_starts() {
        let t = task(Some("2026-12-10 02:00"));
        assert_eq!(plan(&t, &[], at("2026-12-11 01:59")), Plan::Wait { next: Some(at("2026-12-11 02:00")) });
        assert_eq!(plan(&t, &[], at("2026-12-11 02:00")), Plan::Start { due: at("2026-12-11 02:00") });
        assert_eq!(plan(&t, &[], at("2026-12-11 02:01")), Plan::Start { due: at("2026-12-11 02:00") });
    }

    #[test]
    fn missed_runs_collapse_into_one() {
        // Closed from Tuesday night to Friday morning: one late run for Friday 2:00.
        let t = task(Some("2026-12-08 02:00"));
        assert_eq!(plan(&t, &[], at("2026-12-11 09:12")), Plan::Start { due: at("2026-12-11 02:00") });
        let no_catch_up = Task { catch_up: false, ..t };
        assert_eq!(plan(&no_catch_up, &[], at("2026-12-11 09:12")), Plan::Skip { due: at("2026-12-11 02:00"), why: Skip::MissedWhileClosed });
        // A single due time hours ago is missed too.
        let once = Task { catch_up: false, ..task(Some("2026-12-10 02:00")) };
        assert!(matches!(plan(&once, &[], at("2026-12-11 09:12")), Plan::Skip { why: Skip::MissedWhileClosed, .. }));
    }

    #[test]
    fn one_run_of_a_task_at_a_time() {
        let t = task(Some("2026-12-10 02:00"));
        let waiting = run(Outcome::Waiting { what: "git push".into() });
        assert_eq!(plan(&t, &[waiting], at("2026-12-11 02:00")), Plan::Skip { due: at("2026-12-11 02:00"), why: Skip::Overlap });
        let done = run(Outcome::Done { words: "ok".into() });
        assert_eq!(plan(&t, &[done], at("2026-12-11 02:00")), Plan::Start { due: at("2026-12-11 02:00") });
    }

    #[test]
    fn a_paused_task_waits_forever() {
        let t = Task { paused: true, ..task(None) };
        assert_eq!(plan(&t, &[], at("2026-12-11 02:00")), Plan::Wait { next: None });
        assert_eq!(next_wake(&[t.clone(), task(Some("2026-12-10 02:00"))]), Some(at("2026-12-11 02:00")));
        assert_eq!(next_wake(&[t]), None);
    }

    #[test]
    fn the_entry_shows_the_most_urgent() {
        let tasks = vec![task(None), Task { id: TaskId(2), ..task(None) }];
        assert_eq!(entry(&tasks, &[]), Entry::Count(2));
        assert_eq!(entry(&[], &[]), Entry::Empty);
        let failed = run(Outcome::Failed { words: "x".into() });
        let waiting = Run { id: RunId(2), task: TaskId(2), outcome: Outcome::Waiting { what: "git push".into() }, ..run(Outcome::Running) };
        assert_eq!(entry(&tasks, std::slice::from_ref(&failed)), Entry::Failed(1));
        assert_eq!(entry(&tasks, &[failed.clone(), waiting]), Entry::Waiting(1));
        // A newer good run clears the failure; a skip doesn't.
        let later = Run { id: RunId(3), started: Some(at("2026-12-11 02:00")), outcome: Outcome::Done { words: "ok".into() }, ..run(Outcome::Running) };
        assert_eq!(entry(&tasks, &[failed.clone(), later]), Entry::Count(2));
        let skipped = Run { id: RunId(4), started: None, due: at("2026-12-11 02:00"), outcome: Outcome::Skipped(Skip::MissedWhileClosed), ..run(Outcome::Running) };
        assert_eq!(entry(&tasks, &[failed, skipped]), Entry::Failed(1));
        assert_eq!(Entry::Waiting(1).words().unwrap().0, "◆ 1 waiting");
    }
}
