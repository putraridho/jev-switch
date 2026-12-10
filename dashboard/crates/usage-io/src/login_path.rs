//! An app opened from Finder, the Dock or a desktop launcher inherits only the system `PATH`
//! (`/usr/bin:/bin:/usr/sbin:/sbin` on macOS), so `claude`, `codex`, `agy`, `grok` and `dsh`
//! in `~/.local/bin`, Homebrew or nvm are "not found". Adopt the user's login-shell `PATH`
//! once at start-up, before any thread runs, so every child sees what a terminal would.
//!
//! Asking an interactive login shell can take seconds (rc files, prompts, version managers),
//! so the answer is kept in the state folder: a launch uses the kept `PATH` at once and asks
//! the shell again on a thread, for the next launch. Only the first launch waits.

use std::process::{Command, Stdio};
use std::time::Duration;

const START: &str = "<<JEV_PATH>>";
const END: &str = "<<JEV_END>>";

/// Puts the login shell's `PATH` in front of the inherited one. Call first thing in `main`,
/// while the process is still single-threaded. Does nothing off Unix or when the shell does
/// not answer within a few seconds.
pub fn adopt() {
    if !cfg!(unix) {
        return;
    }
    let cache = crate::engine_bridge::state_dir().map(|dir| dir.join(CACHE_FILE));
    let kept = cache.as_deref().and_then(|path| std::fs::read_to_string(path).ok()).filter(|p| !p.trim().is_empty());
    let refresh_later = kept.is_some();
    let login = if let Some(kept) = kept {
        kept.trim().to_string()
    } else {
        let Some(fresh) = ask_login_shell() else { return };
        if let Some(path) = &cache {
            keep(path, &fresh);
        }
        fresh
    };
    let current = std::env::var("PATH").unwrap_or_default();
    // Set while the process is still single-threaded; only then may a thread start.
    std::env::set_var("PATH", merge(&login, &current));
    // This launch used what was kept: ask the shell again, off the start-up path, for next time.
    if let Some(path) = cache.filter(|_| refresh_later) {
        std::thread::spawn(move || {
            if let Some(fresh) = ask_login_shell() {
                keep(&path, &fresh);
            }
        });
    }
}

/// The kept login-shell `PATH`, in the state folder.
const CACHE_FILE: &str = "flashboard-login-path";

/// Keeps `path_value` for the next launch; best effort (a launch without it just asks again).
fn keep(file: &std::path::Path, path_value: &str) {
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, path_value);
}

/// `login`'s folders, then any of `current`'s it lacks, in order and without repeats.
fn merge(login: &str, current: &str) -> String {
    let mut seen = Vec::new();
    for dir in login.split(':').chain(current.split(':')) {
        if !dir.is_empty() && !seen.contains(&dir) {
            seen.push(dir);
        }
    }
    seen.join(":")
}

/// The text between the markers: rc files may print banners around it.
fn extract(stdout: &str) -> Option<&str> {
    let path = stdout.split(START).nth(1)?.split(END).next()?;
    (!path.is_empty()).then_some(path)
}

fn ask_login_shell() -> Option<String> {
    let shell = std::env::var("SHELL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/bin/sh".into());
    let script = format!("printf '{START}%s{END}' \"$PATH\"");
    let mut child = Command::new(shell)
        .args(["-ilc", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let (tx, rx) = std::sync::mpsc::channel();
    let stdout = child.stdout.take();
    std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut out) = stdout {
            let _ = std::io::Read::read_to_string(&mut out, &mut text);
        }
        let _ = tx.send(text);
    });
    let text = rx.recv_timeout(Duration::from_secs(5)).ok();
    let _ = child.kill();
    let _ = child.wait();
    extract(&text?).map(str::to_string)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;

    #[test]
    fn login_folders_come_first_and_repeats_go() {
        assert_eq!(merge("/a:/usr/bin:/b", "/usr/bin:/bin:/a"), "/a:/usr/bin:/b:/bin");
        assert_eq!(merge("", "/usr/bin"), "/usr/bin");
    }

    #[test]
    fn rc_file_noise_around_the_markers_is_ignored() {
        assert_eq!(extract("welcome!\n<<JEV_PATH>>/x:/y<<JEV_END>>bye"), Some("/x:/y"));
        assert_eq!(extract("no markers"), None);
        assert_eq!(extract("<<JEV_PATH>><<JEV_END>>"), None);
    }

    #[test]
    #[cfg(unix)]
    fn the_login_shell_answers_with_a_path() {
        let path = ask_login_shell().expect("a login shell answers");
        assert!(path.split(':').any(|d| d == "/usr/bin" || d == "/bin"), "{path}");
    }
}
