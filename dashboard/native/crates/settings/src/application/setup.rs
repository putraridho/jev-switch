//! What the provider setup sheet needs from outside: running a command (the install, the
//! provider's own sign-in) with its output followed and stoppable, and keeping a key in the
//! env file. Both block; the screen calls them on the background executor.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use jev_usage_core::ipc::ProviderKey;

/// How a job ended without finishing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Failure {
    /// It was stopped (Cancel, or the sheet closed).
    Cancelled,
    /// It failed, and the sentence that says why.
    Failed(String),
}

/// A job's shared state: what it printed, and whether it was asked to stop. The adapter
/// pushes lines and watches [`Run::cancelled`]; the screen reads the last line and cancels.
#[derive(Debug, Default)]
pub struct Run {
    last: Mutex<Option<String>>,
    cancelled: AtomicBool,
}

impl Run {
    /// A new run, shared between the screen and the adapter.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The job printed `line` (blank lines are not kept).
    pub fn push(&self, line: &str) {
        let line = line.trim();
        if !line.is_empty() {
            *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(line.to_owned());
        }
    }

    /// The last line printed.
    pub fn last(&self) -> Option<String> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Asks the job to stop.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    /// Whether the job was asked to stop.
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

/// Running a command line (`npm i -g @openai/codex`, `codex login`).
pub trait Commands: Send + Sync {
    /// Runs `command` to its end, pushing each line it prints onto `run`, and stops it when
    /// `run` is cancelled. Blocks. `Ok` when it exited successfully.
    fn run(&self, command: &str, run: &Run) -> Result<(), Failure>;
}

/// What a key had before it was replaced, to put back if the provider refuses the new one.
/// It holds a secret: it has no `Debug` text and is dropped as soon as the check is over.
pub struct Previous(pub Option<String>);

impl std::fmt::Debug for Previous {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Previous(..)")
    }
}

/// Keeping a provider's key in the env file.
pub trait Keys: Send + Sync {
    /// Sets `provider`'s key to `key`, keeping every other line of the file, and returns what
    /// it was. Blocks. On failure nothing changes.
    fn save(&self, provider: ProviderKey, key: &str) -> Result<Previous, Failure>;

    /// Puts `previous` back (removing the key when there was none). Blocks.
    fn restore(&self, provider: ProviderKey, previous: Previous) -> Result<(), Failure>;
}

/// The setup sheet's ports, handed over together.
#[derive(Clone)]
pub struct SetupPorts {
    /// Running the install and the sign-in.
    pub commands: Arc<dyn Commands>,
    /// Keeping the key.
    pub keys: Arc<dyn Keys>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_keeps_the_last_non_blank_line() {
        let run = Run::new();
        assert_eq!(run.last(), None);
        run.push("added 1 package");
        run.push("   ");
        assert_eq!(run.last().as_deref(), Some("added 1 package"));
        assert!(!run.cancelled());
        run.cancel();
        assert!(run.cancelled());
    }

    #[test]
    fn a_previous_key_never_prints() {
        assert_eq!(format!("{:?}", Previous(Some("sk-secret".into()))), "Previous(..)");
    }
}
