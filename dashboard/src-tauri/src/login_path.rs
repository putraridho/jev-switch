//! An app opened from Finder, the Dock or a desktop launcher inherits only the system `PATH`
//! (`/usr/bin:/bin:/usr/sbin:/sbin` on macOS), so `claude`, `codex`, `agy`, `grok` and `dsh`
//! in `~/.local/bin`, Homebrew or nvm are "not found". Adopt the user's login-shell `PATH`
//! once at start-up, before any thread runs, so every child sees what a terminal would.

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
    let Some(login) = ask_login_shell() else { return };
    let current = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", merge(&login, &current));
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
