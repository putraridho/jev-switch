//! A shell in a pseudo-terminal (`portable-pty`: ConPTY on Windows, a pty on Linux and macOS).
//! A thread reads its output into the screen and wakes the view; the view never waits for it.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};

use super::emulator::Emulator;
use crate::application::ports::{Display, Drive, Process, Spawn, SpawnError, Spawner, Wake};
use crate::domain::screen::{Cell, Snapshot};

/// The person's login shell: `$SHELL`, else `sh` (`%COMSPEC%`, else `cmd.exe`, on Windows).
pub fn login_shell() -> (String, Vec<String>) {
    if cfg!(windows) {
        (std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_owned()), Vec::new())
    } else {
        (std::env::var("SHELL").ok().filter(|shell| !shell.is_empty()).unwrap_or_else(|| "/bin/sh".to_owned()), vec!["-l".to_owned()])
    }
}

/// A program's name for a tab: "zsh" for `/bin/zsh`.
pub fn tab_name(program: &str) -> String {
    Path::new(program).file_stem().map_or_else(|| program.to_owned(), |name| name.to_string_lossy().into_owned())
}

/// Starts shells in pseudo-terminals.
#[derive(Clone, Copy, Debug, Default)]
pub struct PtySpawner;

/// A process in a pseudo-terminal.
struct Pty {
    screen: Arc<Emulator>,
    writer: Mutex<Box<dyn Write + Send>>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    /// The exit code, or -1 while it runs (an exit by signal reads as 1).
    exit: AtomicI64,
    ended: AtomicBool,
}

impl Spawner for PtySpawner {
    fn spawn(&self, spec: &Spawn, wake: Wake) -> Result<Arc<dyn Process>, SpawnError> {
        if !spec.folder.is_dir() {
            return Err(SpawnError::FolderGone(spec.folder.clone()));
        }
        let fail = |error: &dyn std::fmt::Display| SpawnError::Failed(error.to_string());
        let pair = native_pty_system().openpty(PtySize { rows: spec.rows, cols: spec.cols, pixel_width: 0, pixel_height: 0 }).map_err(|e| fail(&e))?;
        let mut command = CommandBuilder::new(&spec.program);
        command.args(&spec.args);
        command.cwd(&spec.folder);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        let mut child = pair.slave.spawn_command(command).map_err(|e| fail(&e))?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(|e| fail(&e))?;
        let writer = pair.master.take_writer().map_err(|e| fail(&e))?;
        let pty = Arc::new(Pty {
            screen: Arc::new(Emulator::new(spec.rows, spec.cols)),
            writer: Mutex::new(writer),
            master: Mutex::new(pair.master),
            killer: Mutex::new(child.clone_killer()),
            exit: AtomicI64::new(-1),
            ended: AtomicBool::new(false),
        });
        let reading = Arc::clone(&pty);
        std::thread::Builder::new()
            .name("terminal-reader".to_owned())
            .spawn(move || {
                let mut buffer = vec![0u8; 16 * 1024];
                while let Ok(n) = reader.read(&mut buffer) {
                    if n == 0 {
                        break;
                    }
                    reading.screen.feed(&buffer[..n]);
                    wake();
                }
                let code = child.wait().map_or(1, |status| i64::from(status.exit_code()));
                reading.exit.store(code, Ordering::Release);
                reading.ended.store(true, Ordering::Release);
                wake();
            })
            .map_err(|e| SpawnError::Failed(e.to_string()))?;
        Ok(pty)
    }
}

impl Drive for Pty {
    fn write(&self, bytes: &[u8]) {
        if self.ended.load(Ordering::Acquire) {
            return;
        }
        if let Ok(mut writer) = self.writer.lock() {
            let _ = writer.write_all(bytes);
            let _ = writer.flush();
        }
    }

    fn resize(&self, rows: u16, cols: u16) {
        if let Ok(master) = self.master.lock() {
            let _ = master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
        }
        self.screen.resize(rows, cols);
    }

    fn kill(&self) {
        if let Ok(mut killer) = self.killer.lock() {
            let _ = killer.kill();
        }
    }
}

impl Display for Pty {
    fn snapshot(&self) -> Arc<Snapshot> {
        self.screen.snapshot()
    }

    fn app_cursor(&self) -> bool {
        self.screen.app_cursor()
    }

    fn bracketed_paste(&self) -> bool {
        self.screen.bracketed_paste()
    }

    fn text(&self, from: Cell, to: Cell) -> String {
        self.screen.text(from, to)
    }

    fn exit(&self) -> Option<i32> {
        self.ended.load(Ordering::Acquire).then(|| i32::try_from(self.exit.load(Ordering::Acquire)).unwrap_or(1))
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        // A closed tab leaves no shell running.
        self.kill();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    // Wide enough that a long temp path (macOS: /private/var/folders/…) stays on one row.
    fn spawn(script: &str) -> Arc<dyn Process> {
        let woke = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&woke);
        let spec = Spawn { program: "/bin/sh".into(), args: vec!["-c".into(), script.into()], folder: std::env::temp_dir(), rows: 5, cols: 200 };
        PtySpawner.spawn(&spec, Arc::new(move || flag.store(true, Ordering::Release))).expect("a shell")
    }

    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(10), "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_shell_runs_in_the_folder_and_its_output_reaches_the_screen() {
        let process = spawn("printf 'hello\\n'; pwd; exit 3");
        until("the exit", || process.exit().is_some());
        assert_eq!(process.exit(), Some(3));
        let text = process.snapshot().rows.iter().map(|row| row.text()).collect::<Vec<_>>().join("\n");
        assert!(text.contains("hello"), "{text}");
        let folder = std::env::temp_dir().canonicalize().unwrap_or_default();
        assert!(text.contains(folder.to_string_lossy().trim_end_matches('/')), "{text}");
    }

    #[test]
    fn typed_input_reaches_the_program_and_a_kill_ends_it() {
        let process = spawn("read line; echo got:$line; sleep 30");
        process.write(b"abc\r");
        until("the echo", || process.snapshot().rows.iter().any(|row| row.text().contains("got:abc")));
        assert_eq!(process.exit(), None);
        process.kill();
        until("the end", || process.exit().is_some());
    }

    #[test]
    fn a_folder_that_is_gone_is_said_so() {
        let spec = Spawn { program: "/bin/sh".into(), args: Vec::new(), folder: "/nonexistent-flashboard-folder".into(), rows: 5, cols: 40 };
        let error = PtySpawner.spawn(&spec, Arc::new(|| {})).err();
        assert_eq!(error, Some(SpawnError::FolderGone("/nonexistent-flashboard-folder".into())));
    }

    #[test]
    fn a_tab_is_named_after_its_program() {
        assert_eq!(tab_name("/bin/zsh"), "zsh");
        assert_eq!(tab_name("cmd.exe"), "cmd");
    }
}
