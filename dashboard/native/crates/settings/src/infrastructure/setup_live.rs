//! The setup sheet's adapters over this machine: [`ProcessCommands`] runs the install and the
//! provider's own sign-in as child processes, [`EnvFileKeys`] keeps a key in `~/.jev-router.env`
//! (changing only that variable's line, written to a temp file and renamed over, owner-only).
//! The key is never logged and never shown again.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use jev_usage_core::ipc::ProviderKey;

use crate::application::setup::{Commands, Failure, Keys, Previous, Run};
use crate::domain::{envfile, setup};

/// How often a running child is looked at for its end or a cancel.
const POLL: Duration = Duration::from_millis(100);

/// Runs a command line as a child process on this machine.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProcessCommands;

/// Pushes each line `from` prints onto `run` (a progress bar's carriage returns count as breaks).
fn follow(from: impl Read + Send + 'static, run: std::sync::Arc<Run>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(from);
        let mut chunk = Vec::new();
        while reader.read_until(b'\n', &mut chunk).is_ok_and(|n| n > 0) {
            let text = String::from_utf8_lossy(&chunk);
            if let Some(line) = text.split(['\r', '\n']).rev().find(|part| !part.trim().is_empty()) {
                run.push(line);
            }
            chunk.clear();
        }
    })
}

impl Commands for ProcessCommands {
    fn run(&self, command: &str, run: &Run) -> Result<(), Failure> {
        let mut words = command.split_whitespace();
        let Some(program) = words.next() else { return Err(Failure::Failed("There is nothing to run.".to_owned())) };
        let mut child = match Command::new(program).args(words).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(Failure::Failed(format!("{program} isn't installed here. Install it, or run the command in a terminal.")));
            }
            Err(error) => return Err(Failure::Failed(format!("Couldn't start {program}: {error}"))),
        };
        // The readers push onto a shared run; they end when the child's pipes close.
        let shared = std::sync::Arc::new(Run::default());
        let readers: Vec<_> = [child.stdout.take().map(|o| follow(o, shared.clone())), child.stderr.take().map(|e| follow(e, shared.clone()))].into_iter().flatten().collect();
        let status = loop {
            if let Some(line) = shared.last() {
                run.push(&line);
            }
            if run.cancelled() {
                // Killing a child that has just exited is fine to ignore.
                child.kill().ok();
                child.wait().ok();
                return Err(Failure::Cancelled);
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(POLL),
                Err(error) => return Err(Failure::Failed(format!("Couldn't follow {program}: {error}"))),
            }
        };
        for reader in readers {
            reader.join().ok();
        }
        if let Some(line) = shared.last() {
            run.push(&line);
        }
        if status.success() {
            Ok(())
        } else {
            let why = run.last().unwrap_or_else(|| format!("{program} stopped with {status}."));
            Err(Failure::Failed(why))
        }
    }
}

/// Keeps keys in the env file at `path`.
#[derive(Clone, Debug)]
pub struct EnvFileKeys {
    path: PathBuf,
}

impl EnvFileKeys {
    /// Over the file at `path` (it need not exist yet).
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// Over the file the usage service and jev-code read (`~/.jev-router.env`, or what
    /// `JEV_ROUTER_ENV` names); `None` when there is no home.
    pub fn system() -> Option<Self> {
        jev_usage_io::engine_bridge::env_file().map(Self::at)
    }

    fn read(&self) -> Result<String, Failure> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => Ok(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(_) => Err(Failure::Failed(format!("Couldn't read {}.", setup::ENV_FILE))),
        }
    }

    /// Writes `text` to a temp file next to the real one (owner-only on Unix) and renames it over.
    fn write(&self, text: &str) -> Result<(), Failure> {
        let failed = |_| Failure::Failed(format!("Couldn't write {}.", setup::ENV_FILE));
        // A link to the file is followed, so the link stays a link.
        let target = std::fs::canonicalize(&self.path).unwrap_or_else(|_| self.path.clone());
        let name = target.file_name().map_or_else(|| "env".to_owned(), |n| n.to_string_lossy().into_owned());
        let temp = target.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let result = options.open(&temp).and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        });
        match result.and_then(|()| std::fs::rename(&temp, &target)) {
            Ok(()) => Ok(()),
            Err(error) => {
                std::fs::remove_file(&temp).ok();
                Err(failed(error))
            }
        }
    }

    fn change(&self, provider: ProviderKey, value: Option<&str>) -> Result<Previous, Failure> {
        let var = setup::key_var(provider).ok_or_else(|| Failure::Failed("This provider has no key.".to_owned()))?;
        let text = self.read()?;
        let previous = Previous(envfile::get(&text, var));
        let next = match value {
            Some(value) => envfile::set(&text, var, value),
            None => envfile::unset(&text, var),
        };
        self.write(&next)?;
        Ok(previous)
    }
}

impl Keys for EnvFileKeys {
    fn save(&self, provider: ProviderKey, key: &str) -> Result<Previous, Failure> {
        self.change(provider, Some(key))
    }

    fn restore(&self, provider: ProviderKey, previous: Previous) -> Result<(), Failure> {
        self.change(provider, previous.0.as_deref()).map(|_| ())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flashboard-setup-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("env")
    }

    #[test]
    fn saves_one_line_and_keeps_the_others() {
        let path = scratch("save");
        std::fs::write(&path, "# mine\nJEV_API_KEY=abc\n").unwrap();
        let keys = EnvFileKeys::at(path.clone());
        let previous = keys.save(ProviderKey::DeepSeek, "sk-new").unwrap();
        assert!(previous.0.is_none());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\nJEV_API_KEY=abc\nDEEPSEEK_API_KEY=sk-new\n");
        keys.restore(ProviderKey::DeepSeek, previous).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\nJEV_API_KEY=abc\n");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn replaces_and_restores_an_old_key() {
        let path = scratch("replace");
        std::fs::write(&path, "DEEPSEEK_API_KEY=old\n").unwrap();
        let keys = EnvFileKeys::at(path.clone());
        let previous = keys.save(ProviderKey::DeepSeek, "new").unwrap();
        assert_eq!(previous.0.as_deref(), Some("old"));
        keys.restore(ProviderKey::DeepSeek, previous).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "DEEPSEEK_API_KEY=old\n");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_new_file_is_owner_only_and_no_temp_file_stays() {
        use std::os::unix::fs::PermissionsExt as _;
        let path = scratch("mode");
        EnvFileKeys::at(path.clone()).save(ProviderKey::DeepSeek, "k").unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn a_provider_with_no_key_is_refused() {
        let keys = EnvFileKeys::at(scratch("none"));
        assert!(matches!(keys.save(ProviderKey::Codex, "k"), Err(Failure::Failed(_))));
    }

    #[cfg(unix)]
    #[test]
    fn runs_a_command_and_follows_its_output() {
        let run = Run::default();
        assert_eq!(ProcessCommands.run("echo hello", &run), Ok(()));
        assert_eq!(run.last().as_deref(), Some("hello"));
        assert!(matches!(ProcessCommands.run("false", &run), Err(Failure::Failed(_))));
        assert!(matches!(ProcessCommands.run("flashboard-no-such-program", &run), Err(Failure::Failed(why)) if why.contains("isn't installed")));
    }

    #[cfg(unix)]
    #[test]
    fn a_cancelled_command_stops() {
        let run = Run::default();
        run.cancel();
        assert_eq!(ProcessCommands.run("sleep 30", &run), Err(Failure::Cancelled));
    }
}
