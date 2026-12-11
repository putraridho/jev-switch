//! The tasks and runs in `scheduled.json` in the app's folder, and in memory where there is
//! none. The file's shapes are this module's own: the domain never sees serde.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use chrono::{NaiveDateTime, Weekday};
use serde::{Deserialize, Serialize};

use crate::application::ports::{Saved, TaskStore};
use crate::domain::run::{Outcome, Run, RunId, Skip};
use crate::domain::task::{May, Task, TaskId, TellYou};
use crate::domain::when::{At, Cron, Interval, When};

/// The file's name in the app's folder.
pub const FILE: &str = "scheduled.json";

/// `scheduled.json` in a folder.
pub struct JsonTasks {
    path: PathBuf,
}

impl JsonTasks {
    /// The file in `dir`.
    pub fn in_dir(dir: &Path) -> Self {
        Self { path: dir.join(FILE) }
    }
}

impl TaskStore for JsonTasks {
    fn load(&self) -> Saved {
        std::fs::read_to_string(&self.path).ok().and_then(|text| serde_json::from_str::<FileV1>(&text).ok()).map(FileV1::into_saved).unwrap_or_default()
    }

    /// Written to a temporary file and moved over the old one, so a crash mid-save never
    /// leaves half a file.
    fn save(&self, saved: &Saved) {
        let Ok(text) = serde_json::to_string_pretty(&FileV1::of(saved)) else { return };
        let tmp = self.path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &self.path);
        }
    }
}

/// Kept in memory only (no app folder, and the sample).
#[derive(Default)]
pub struct MemoryTasks(RefCell<Saved>);

impl MemoryTasks {
    /// A store that starts with `saved`.
    pub fn new(saved: Saved) -> Self {
        Self(RefCell::new(saved))
    }
}

impl TaskStore for MemoryTasks {
    fn load(&self) -> Saved {
        self.0.borrow().clone()
    }

    fn save(&self, saved: &Saved) {
        *self.0.borrow_mut() = saved.clone();
    }
}

const STAMP: &str = "%Y-%m-%dT%H:%M:%S";

fn stamp(t: NaiveDateTime) -> String {
    t.format(STAMP).to_string()
}

fn read_stamp(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, STAMP).ok()
}

#[derive(Serialize, Deserialize)]
struct FileV1 {
    version: u32,
    tasks: Vec<TaskV1>,
    #[serde(default)]
    runs: Vec<RunV1>,
}

#[derive(Serialize, Deserialize)]
struct TaskV1 {
    id: u64,
    name: String,
    prompt: String,
    when: WhenV1,
    folder: String,
    may: String,
    tell: String,
    #[serde(default = "yes")]
    catch_up: bool,
    #[serde(default)]
    paused: bool,
    created: String,
    #[serde(default)]
    last_due: Option<String>,
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum WhenV1 {
    Hourly { minute: u8 },
    Daily { hour: u8, minute: u8 },
    Weekdays { hour: u8, minute: u8 },
    Weekly { day: u8, hour: u8, minute: u8 },
    Every { minutes: u32 },
    Cron { fields: String },
}

#[derive(Serialize, Deserialize)]
struct RunV1 {
    id: u64,
    task: u64,
    due: String,
    #[serde(default)]
    started: Option<String>,
    #[serde(default)]
    ended: Option<String>,
    outcome: String,
    #[serde(default)]
    words: String,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    session: Option<String>,
}

impl FileV1 {
    fn of(saved: &Saved) -> Self {
        Self { version: 1, tasks: saved.tasks.iter().map(TaskV1::of).collect(), runs: saved.runs.iter().map(RunV1::of).collect() }
    }

    /// What can be read; a task or run that can't (written by a newer Flashboard) is left out.
    fn into_saved(self) -> Saved {
        Saved { tasks: self.tasks.into_iter().filter_map(TaskV1::into_task).collect(), runs: self.runs.into_iter().filter_map(RunV1::into_run).collect() }
    }
}

impl TaskV1 {
    fn of(t: &Task) -> Self {
        Self {
            id: t.id.0,
            name: t.name.clone(),
            prompt: t.prompt.clone(),
            when: WhenV1::of(&t.when),
            folder: t.folder.clone(),
            may: t.may.label().to_lowercase(),
            tell: match t.tell {
                TellYou::NeedsMeOrFails => "needs_me_or_fails",
                TellYou::EveryRun => "every_run",
                TellYou::Never => "never",
            }
            .to_owned(),
            catch_up: t.catch_up,
            paused: t.paused,
            created: stamp(t.created),
            last_due: t.last_due.map(stamp),
        }
    }

    fn into_task(self) -> Option<Task> {
        let may = May::ALL.into_iter().find(|m| m.label().eq_ignore_ascii_case(&self.may))?;
        let tell = match self.tell.as_str() {
            "every_run" => TellYou::EveryRun,
            "never" => TellYou::Never,
            _ => TellYou::NeedsMeOrFails,
        };
        Some(Task {
            id: TaskId(self.id),
            name: self.name,
            prompt: self.prompt,
            when: self.when.into_when()?,
            folder: self.folder,
            may,
            tell,
            catch_up: self.catch_up,
            paused: self.paused,
            created: read_stamp(&self.created)?,
            last_due: self.last_due.as_deref().and_then(read_stamp),
        })
    }
}

impl WhenV1 {
    fn of(when: &When) -> Self {
        match *when {
            When::Hourly { minute } => Self::Hourly { minute },
            When::Daily(at) => Self::Daily { hour: at.hour(), minute: at.minute() },
            When::Weekdays(at) => Self::Weekdays { hour: at.hour(), minute: at.minute() },
            When::Weekly { day, at } => Self::Weekly { day: day.num_days_from_monday() as u8, hour: at.hour(), minute: at.minute() },
            When::Every(every) => Self::Every { minutes: every.in_minutes() },
            When::Cron(ref cron) => Self::Cron { fields: cron.text().to_owned() },
        }
    }

    fn into_when(self) -> Option<When> {
        Some(match self {
            Self::Hourly { minute } => When::Hourly { minute: (minute < 60).then_some(minute)? },
            Self::Daily { hour, minute } => When::Daily(At::new(hour, minute)?),
            Self::Weekdays { hour, minute } => When::Weekdays(At::new(hour, minute)?),
            Self::Weekly { day, hour, minute } => When::Weekly { day: Weekday::try_from(day).ok()?, at: At::new(hour, minute)? },
            Self::Every { minutes } => When::Every(Interval::minutes(minutes)?),
            Self::Cron { fields } => When::Cron(Cron::parse(&fields).ok()?),
        })
    }
}

impl RunV1 {
    fn of(r: &Run) -> Self {
        let (outcome, words) = match &r.outcome {
            Outcome::Running => ("running", String::new()),
            Outcome::Waiting { what } => ("waiting", what.clone()),
            Outcome::Done { words } => ("done", words.clone()),
            Outcome::Failed { words } => ("failed", words.clone()),
            Outcome::Skipped(Skip::Overlap) => ("skipped_overlap", String::new()),
            Outcome::Skipped(Skip::MissedWhileClosed) => ("skipped_missed", String::new()),
            Outcome::Skipped(Skip::FolderGone) => ("skipped_folder_gone", String::new()),
        };
        Self { id: r.id.0, task: r.task.0, due: stamp(r.due), started: r.started.map(stamp), ended: r.ended.map(stamp), outcome: outcome.to_owned(), words, provider: r.provider.clone(), session: r.session.clone() }
    }

    fn into_run(self) -> Option<Run> {
        let outcome = match self.outcome.as_str() {
            "running" => Outcome::Running,
            "waiting" => Outcome::Waiting { what: self.words },
            "done" => Outcome::Done { words: self.words },
            "failed" => Outcome::Failed { words: self.words },
            "skipped_overlap" => Outcome::Skipped(Skip::Overlap),
            "skipped_missed" => Outcome::Skipped(Skip::MissedWhileClosed),
            "skipped_folder_gone" => Outcome::Skipped(Skip::FolderGone),
            _ => return None,
        };
        Some(Run {
            id: RunId(self.id),
            task: TaskId(self.task),
            due: read_stamp(&self.due)?,
            started: self.started.as_deref().and_then(read_stamp),
            ended: self.ended.as_deref().and_then(read_stamp),
            outcome,
            provider: self.provider,
            session: self.session,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::fixture;

    #[test]
    fn the_file_round_trips_every_shape() {
        let dir = std::env::temp_dir().join(format!("flashboard-schedule-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = JsonTasks::in_dir(&dir);
        assert_eq!(store.load(), Saved::default());
        let mut saved = fixture::saved();
        saved.tasks[3].when = When::parse_custom("0 */4 * * 1-5").unwrap();
        saved.tasks[2].when = When::parse_custom("90m").unwrap();
        store.save(&saved);
        assert_eq!(store.load(), saved);
        std::fs::write(dir.join(FILE), "not json").unwrap();
        assert_eq!(store.load(), Saved::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
