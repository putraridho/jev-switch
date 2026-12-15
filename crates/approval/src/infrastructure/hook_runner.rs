//! OS process adapter for running extension hook commands with bounded stderr and timeouts.

use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jev_shared::infrastructure::platform::shell;

use crate::application::extension_hooks::runner::{kept_text, HookCommandRunner, Ran, STDERR_LIMIT};
use crate::application::extension_hooks::{Event, Hooks};
use crate::application::extensions::Places;

/// Host OS shell adapter for [`HookCommandRunner`].
#[derive(Debug, Default)]
pub struct OsHookRunner;

impl HookCommandRunner for OsHookRunner {
    fn run(&self, command: &str, dir: &Path, input: &str, event: Event, tool: Option<&str>, timeout: Duration) -> Ran {
        run_command(command, dir, input, event, tool, timeout)
    }
}

/// Loads hooks from `places` wired with [`OsHookRunner`].
pub fn load_hooks(places: &Places) -> Hooks {
    Hooks::load_with_runner(places, Arc::new(OsHookRunner))
}

/// Stop the hook and everything it started: its process group on Unix (made with
/// `process_group(0)` below), its process tree on Windows.
fn kill_tree(pid: u32) {
    #[cfg(unix)]
    if let Some(target) = i32::try_from(pid).ok().filter(|p| *p > 0).map(|p| -p) {
        // SAFETY: plain `kill(2)` on a negative pid: the process group made below.
        unsafe {
            libc::kill(target, libc::SIGKILL);
        }
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Executes a single hook command in the host shell with stdin payload, bounded stderr, and timeout.
pub fn run_command(command: &str, dir: &Path, input: &str, event: Event, tool: Option<&str>, timeout: Duration) -> Ran {
    let mut cmd = shell(command);
    cmd.current_dir(dir)
        .env("JEV_HOOK_EVENT", event.as_str())
        .env("JEV_HOOK_TOOL", tool.unwrap_or(""))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return Ran::NotStarted(e.to_string()),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let input = input.to_string();
        std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
    }
    let written = Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    let (sent, received) = std::sync::mpsc::channel::<()>();
    if let Some(mut s) = child.stderr.take() {
        let written = written.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            loop {
                let n = match std::io::Read::read(&mut s, &mut chunk) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                };
                if let Ok(mut w) = written.lock() {
                    let room = (STDERR_LIMIT + 1).saturating_sub(w.len());
                    w.extend_from_slice(&chunk[..n.min(room)]);
                }
            }
            let _ = sent.send(());
        });
    } else {
        drop(sent);
    }
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() >= timeout => {
                kill_tree(child.id());
                let _ = child.kill();
                let _ = child.wait();
                return Ran::TimedOut;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return Ran::NotStarted(e.to_string()),
        }
    };
    let _ = received.recv_timeout(Duration::from_millis(500));
    let stderr = written.lock().map(|w| kept_text(&w)).unwrap_or_default();
    Ran::Exited { code: status.code().unwrap_or(-1), stderr }
}
