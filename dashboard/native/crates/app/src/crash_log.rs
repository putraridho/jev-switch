//! The crash log: every panic appends one line (when, the version, the thread, and the file
//! base name and line, never a path or the payload) to `crash.log` in Flashboard's log folder,
//! so a crash on someone's machine says where it happened. A panic inside the window system's
//! callbacks can't unwind and aborts the app, and the shipped build has no symbols, so the
//! system's crash report alone can't say.

use std::io::Write;
use std::path::{Path, PathBuf};

/// The log's file name inside [`folder`].
const FILE: &str = "crash.log";

/// Flashboard's log folder: `~/Library/Logs/Flashboard` on macOS (where Console looks), else
/// `flashboard-logs` in the state folder.
pub fn folder() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|home| Path::new(&home).join("Library/Logs/Flashboard"))
    } else {
        jev_usage_io::engine_bridge::state_dir().map(|state| state.join("flashboard-logs"))
    }
}

/// One line of the log.
pub fn line(unix_secs: u64, version: &str, thread: &str, place: &str) -> String {
    format!("{unix_secs} flashboard {version} panicked on thread {thread} at {place}\n")
}

/// Keeps the panic hook already set (hardening's stderr line) and also appends the panic to
/// the log. Call after the hardening, before any thread starts.
pub fn install() {
    let Some(folder) = folder() else { return };
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let thread = std::thread::current();
        let text = line(when, env!("CARGO_PKG_VERSION"), thread.name().unwrap_or("unnamed"), &jev_usage_io::hardening::panic_place(info));
        let _ = append(&folder, &text);
    }));
}

/// Appends `text` to the log in `folder`, creating both owner-only.
fn append(folder: &Path, text: &str) -> std::io::Result<()> {
    let mut dirs = std::fs::DirBuilder::new();
    dirs.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut dirs, 0o700);
    dirs.create(folder)?;
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(folder.join(FILE))?.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_says_when_which_version_thread_and_place() {
        assert_eq!(line(1_765_440_000, "1.0.2", "main", "screen.rs:42"), "1765440000 flashboard 1.0.2 panicked on thread main at screen.rs:42\n");
    }

    #[test]
    fn lines_are_appended_to_an_owner_only_file() {
        let dir = std::env::temp_dir().join(format!("flashboard-crash-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        append(&dir, "one\n").unwrap();
        append(&dir, "two\n").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), "one\ntwo\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
