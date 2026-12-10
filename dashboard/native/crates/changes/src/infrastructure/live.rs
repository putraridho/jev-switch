//! The real clock and the ports over a real folder: git run as a child process.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use super::git_cli::GitCli;
use crate::application::ports::{ChangesPorts, Clock, SessionLabel};

/// The system's clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX))
    }
}

/// The ports over the repository in `folder`, read with the `git` program.
pub fn ports(folder: impl Into<PathBuf>, session: SessionLabel) -> ChangesPorts {
    ChangesPorts::new(Arc::new(GitCli), folder.into(), session, Arc::new(SystemClock))
}
