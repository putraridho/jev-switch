//! Local wall time from the system, and whether a folder is there.

use std::path::PathBuf;

use chrono::{Local, NaiveDateTime, TimeZone};

use crate::application::ports::{Clock, Folders};

/// The system's local clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> NaiveDateTime {
        Local::now().naive_local()
    }

    /// Through a daylight-saving change: a time that happens twice is the first, and a time
    /// the clocks skip is an hour later (2:30 AM on the spring-forward night runs at 3:30).
    fn until(&self, t: NaiveDateTime) -> std::time::Duration {
        let instant = Local.from_local_datetime(&t).earliest().or_else(|| Local.from_local_datetime(&(t + chrono::Duration::hours(1))).earliest());
        instant.and_then(|i| (i - Local::now()).to_std().ok()).unwrap_or_default()
    }
}

/// `folder` with a leading `~` as the home folder.
pub fn expand(folder: &str) -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    match (folder.strip_prefix("~"), home) {
        (Some(rest), Some(home)) => home.join(rest.trim_start_matches(['/', '\\'])),
        _ => PathBuf::from(folder),
    }
}

/// The disk.
pub struct DiskFolders;

impl Folders for DiskFolders {
    fn exists(&self, folder: &str) -> bool {
        expand(folder).is_dir()
    }
}
