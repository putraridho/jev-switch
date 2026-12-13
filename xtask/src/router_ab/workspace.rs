//! The folder a run works in: a snapshot of one revision with no history, as its own repository.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn repo_root() -> anyhow::Result<PathBuf> {
    let out = Command::new("git").args(["rev-parse", "--show-toplevel"]).output()?;
    anyhow::ensure!(out.status.success(), "not inside a git repository");
    Ok(PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
}

fn git(dir: &Path, args: &[&str]) -> anyhow::Result<Vec<u8>> {
    let out = Command::new("git").args(["-c", "user.name=router-ab", "-c", "user.email=router-ab@localhost", "-c", "commit.gpgsign=false"]).args(args).current_dir(dir).output()?;
    anyhow::ensure!(out.status.success(), "git {args:?} in {}: {}", dir.display(), String::from_utf8_lossy(&out.stderr).trim());
    Ok(out.stdout)
}

/// `rev`'s files in `dir` (emptied first), committed once in a new repository: the agent sees the
/// code as it was and nothing of what came after.
///
/// The files get the current time, not the commit's (`tar -m`): every run builds into one shared
/// target folder, and cargo, which names workspace crates by their path inside the workspace,
/// would take sources older than its last build for unchanged and reuse that build. Callers
/// reuse one `dir` for the same reason: the build's dependency lists then name files that exist.
pub fn snapshot(repo: &Path, rev: &str, dir: &Path) -> anyhow::Result<()> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    let mut archive = Command::new("git").args(["archive", "--format=tar", rev]).current_dir(repo).stdout(Stdio::piped()).spawn()?;
    let stdout = archive.stdout.take().ok_or_else(|| anyhow::anyhow!("git archive has no output"))?;
    let untar = Command::new("tar").args(["-x", "-m", "-C"]).arg(dir).stdin(stdout).status()?;
    anyhow::ensure!(archive.wait()?.success() && untar.success(), "could not extract {rev}");
    git(dir, &["init", "-q"])?;
    git(dir, &["add", "-A"])?;
    git(dir, &["commit", "-qm", "start"])?;
    Ok(())
}

/// Put `commit`'s version of each hidden path into `dir`, over whatever the agent left there.
pub fn overlay(repo: &Path, commit: &str, hidden: &[String], dir: &Path) -> anyhow::Result<()> {
    for path in hidden {
        let body = git(repo, &["show", &format!("{commit}:{path}")])?;
        let to = dir.join(path);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(to, body)?;
    }
    Ok(())
}

/// Everything the agent changed, new files included, as one patch.
pub fn diff(dir: &Path) -> anyhow::Result<Vec<u8>> {
    git(dir, &["add", "-A"])?;
    git(dir, &["diff", "--cached", "--no-color"])
}
