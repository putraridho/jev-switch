//! A run: one time a task's schedule fired, and what came of it.

use chrono::{Datelike, Duration, NaiveDateTime, Timelike};

use super::task::TaskId;
use super::when::clock_words;

/// A run's lasting identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct RunId(pub u64);

/// Why a due run did not start.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Skip {
    /// The last run of the same task was still going or waiting for you.
    Overlap,
    /// Flashboard was closed when it was due, and the task doesn't catch up.
    MissedWhileClosed,
    /// The task's folder isn't there; the task is paused.
    FolderGone,
}

/// Where a run is, or how it ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Its turn is running.
    Running,
    /// It asked for something and waits for you; `what` is what it wants ("git push").
    Waiting {
        /// What it wants to do.
        what: String,
    },
    /// It finished; `words` is its summary ("Opened PR #61, checks pass").
    Done {
        /// What it did.
        words: String,
    },
    /// It stopped on an error; `words` says what broke.
    Failed {
        /// What broke.
        words: String,
    },
    /// It never started.
    Skipped(Skip),
}

impl Outcome {
    /// Whether the run still holds its task (a new run of the same task would overlap).
    pub fn is_live(&self) -> bool {
        matches!(self, Self::Running | Self::Waiting { .. })
    }

    /// The tone the page draws it in.
    pub fn tone(&self) -> Tone {
        match self {
            Self::Running => Tone::Running,
            Self::Waiting { .. } => Tone::Waiting,
            Self::Done { .. } => Tone::Done,
            Self::Failed { .. } => Tone::Failed,
            Self::Skipped(_) => Tone::Quiet,
        }
    }

    /// The outcome in a few words, without when.
    pub fn words(&self) -> String {
        match self {
            Self::Running => "Running".to_owned(),
            Self::Waiting { what } => format!("Waiting for you: wants to run {what}"),
            Self::Done { words } | Self::Failed { words } => words.clone(),
            Self::Skipped(Skip::Overlap) => "Skipped: the last run was still going".to_owned(),
            Self::Skipped(Skip::MissedWhileClosed) => "Missed: Flashboard was closed".to_owned(),
            Self::Skipped(Skip::FolderGone) => "Skipped: the folder isn't there".to_owned(),
        }
    }
}

/// How a result is drawn: a mark and a colour, always with words.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// ● running.
    Running,
    /// ◆ waiting for you (the decide colour).
    Waiting,
    /// ✓ done (added).
    Done,
    /// ✗ failed (alert).
    Failed,
    /// – skipped or missed (faint).
    Quiet,
}

impl Tone {
    /// Its mark.
    pub fn mark(self) -> &'static str {
        match self {
            Self::Running => "●",
            Self::Waiting => "◆",
            Self::Done => "✓",
            Self::Failed => "✗",
            Self::Quiet => "–",
        }
    }
}

/// One run of a task.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Run {
    /// Its identity.
    pub id: RunId,
    /// The task it ran.
    pub task: TaskId,
    /// When it was due.
    pub due: NaiveDateTime,
    /// When it started (`None` when it was skipped).
    pub started: Option<NaiveDateTime>,
    /// When it ended (`None` while it runs or waits).
    pub ended: Option<NaiveDateTime>,
    /// Where it is or how it ended.
    pub outcome: Outcome,
    /// The provider that answered, once known ("Codex").
    pub provider: Option<String>,
    /// The saved session it is, once its first turn is saved; opening it opens the run.
    pub session: Option<String>,
}

impl Run {
    /// Whether it started later than due (it caught up after Flashboard was closed).
    pub fn late(&self) -> bool {
        self.started.is_some_and(|s| s - self.due > Duration::minutes(LATE_AFTER_MINUTES))
    }

    /// How long it ran, once it ended ("6m 12s", "48s").
    pub fn took(&self) -> Option<String> {
        let secs = (self.ended? - self.started?).num_seconds().max(0);
        Some(if secs >= 60 { format!("{}m {:02}s", secs / 60, secs % 60) } else { format!("{secs}s") })
    }
}

/// A run that starts more than this late is shown as late.
pub const LATE_AFTER_MINUTES: i64 = 2;

/// `t` as the page says it from `now`: "today 2:06 AM", "tomorrow 2:00 AM", "Thu 2:00 AM"
/// within a week either side, else "Fri 4 Dec".
pub fn when_words(t: NaiveDateTime, now: NaiveDateTime) -> String {
    let days = (t.date() - now.date()).num_days();
    let clock = clock_words(t.hour() as u8, t.minute() as u8);
    let day = t.format("%a").to_string();
    match days {
        0 => format!("today {clock}"),
        1 => format!("tomorrow {clock}"),
        -1 => format!("yesterday {clock}"),
        -6..=6 => format!("{day} {clock}"),
        _ => format!("{day} {} {}", t.day(), t.format("%b")),
    }
}

/// `when_words` starting with a capital ("Today 2:00 AM"), for a run's first column.
pub fn when_title(t: NaiveDateTime, now: NaiveDateTime) -> String {
    let words = when_words(t, now);
    let mut chars = words.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn times_read_from_now() {
        let now = at("2026-12-11 09:40");
        assert_eq!(when_words(at("2026-12-11 02:06"), now), "today 2:06 AM");
        assert_eq!(when_words(at("2026-12-12 02:00"), now), "tomorrow 2:00 AM");
        assert_eq!(when_words(at("2026-12-10 02:00"), now), "yesterday 2:00 AM");
        assert_eq!(when_words(at("2026-12-14 08:30"), now), "Mon 8:30 AM");
        assert_eq!(when_words(at("2026-12-04 09:00"), now), "Fri 4 Dec");
        assert_eq!(when_title(at("2026-12-11 02:00"), now), "Today 2:00 AM");
    }

    #[test]
    fn a_run_knows_how_long_and_how_late() {
        let mut run = Run { id: RunId(1), task: TaskId(1), due: at("2026-12-11 02:00"), started: Some(at("2026-12-11 02:00")), ended: None, outcome: Outcome::Running, provider: None, session: None };
        assert!(run.outcome.is_live());
        assert_eq!(run.took(), None);
        run.ended = Some(at("2026-12-11 02:06") + Duration::seconds(12));
        assert_eq!(run.took().as_deref(), Some("6m 12s"));
        assert!(!run.late());
        run.started = Some(at("2026-12-11 09:12"));
        assert!(run.late());
    }
}
