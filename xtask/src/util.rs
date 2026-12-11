//! Helpers every command shares: the repository root and running a program for its output.

use std::path::PathBuf;
use std::process::Command;

/// The repository root (the folder above `xtask/`), whatever the current directory is.
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask sits in the repository root").to_path_buf()
}

/// Run `program args` and return its stdout as lines, or `None` when it fails to start or exits non-zero.
pub fn lines(program: &str, args: &[&str]) -> Option<Vec<String>> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect())
}
