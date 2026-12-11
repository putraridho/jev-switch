//! Commit and push with the `git` program: the one place Flashboard changes a repository, and
//! only when the commit card or Push is pressed.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::application::ports::GitError;
use crate::application::publish::Publish;
use crate::domain::numstat::parse_numstat;
use crate::domain::pull::CommitFile;
use crate::domain::status::Status;

/// Commit and push over `git`.
#[derive(Clone, Copy, Debug, Default)]
pub struct GitPublish;

/// What `git push` is told: with an upstream plain `push`, else it sets one on `origin`.
pub fn push_args(branch: &str, has_upstream: bool) -> Vec<String> {
    if has_upstream {
        vec!["push".to_owned()]
    } else {
        vec!["push".to_owned(), "--set-upstream".to_owned(), "origin".to_owned(), branch.to_owned()]
    }
}

/// `git` in `folder` with `args`, `stdin` given to it; its output, or why it failed.
fn git(folder: &Path, args: &[&str], stdin: Option<&str>) -> Result<String, GitError> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["-c", "core.quotepath=off", "-c", "color.ui=never"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| if error.kind() == std::io::ErrorKind::NotFound { GitError::Missing } else { GitError::Failed(error.to_string()) })?;
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let _ = pipe.write_all(text.as_bytes());
    }
    let out = child.wait_with_output().map_err(|error| GitError::Failed(error.to_string()))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    if stderr.to_ascii_lowercase().contains("not a git repository") {
        return Err(GitError::NotARepository);
    }
    let reason = stderr.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("git failed");
    Err(GitError::Failed(reason.trim().to_owned()))
}

impl Publish for GitPublish {
    fn files(&self, folder: &Path) -> Result<Vec<CommitFile>, GitError> {
        let status = Status::parse(&git(folder, &["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"], None)?);
        let stats = if status.unborn { Vec::new() } else { parse_numstat(&git(folder, &["diff", "--numstat", "-z", "--no-ext-diff", "HEAD"], None).unwrap_or_default()) };
        Ok(status
            .entries
            .iter()
            .map(|entry| {
                let (added, removed) = match stats.iter().find(|stat| stat.path == entry.path) {
                    Some(stat) => (stat.added.unwrap_or(0), stat.removed.unwrap_or(0)),
                    None => (std::fs::read_to_string(folder.join(&entry.path)).map_or(0, |text| text.lines().count() as u32), 0),
                };
                CommitFile { path: entry.path.clone(), staged: entry.staged.is_some(), added, removed, ticked: true }
            })
            .collect())
    }

    fn commit(&self, folder: &Path, message: &str, paths: &[String]) -> Result<(), GitError> {
        if message.trim().is_empty() {
            return Err(GitError::Failed("The commit message is empty".to_owned()));
        }
        if paths.is_empty() {
            return Err(GitError::Failed("No file is ticked".to_owned()));
        }
        let mut add = vec!["add", "-A", "--"];
        add.extend(paths.iter().map(String::as_str));
        git(folder, &add, None)?;
        let mut commit = vec!["commit", "--only", "-F", "-", "--"];
        commit.extend(paths.iter().map(String::as_str));
        git(folder, &commit, Some(message)).map(|_| ())
    }

    fn push(&self, folder: &Path) -> Result<(), GitError> {
        let branch = git(folder, &["rev-parse", "--abbrev-ref", "HEAD"], None)?.trim().to_owned();
        if branch == "HEAD" {
            return Err(GitError::Failed("A detached head has no branch to push".to_owned()));
        }
        let has_upstream = git(folder, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"], None).is_ok();
        let args = push_args(&branch, has_upstream);
        git(folder, &args.iter().map(String::as_str).collect::<Vec<_>>(), None).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("flashboard-publish-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        for args in [&["init", "-q", "-b", "main"][..], &["config", "user.email", "t@example.com"], &["config", "user.name", "T"], &["config", "commit.gpgsign", "false"]] {
            git(&dir, args, None).expect("git setup");
        }
        dir
    }

    #[test]
    fn a_push_sets_the_upstream_only_when_there_is_none() {
        assert_eq!(push_args("b", true), ["push"]);
        assert_eq!(push_args("b", false), ["push", "--set-upstream", "origin", "b"]);
    }

    #[test]
    fn a_commit_takes_the_ticked_files_and_leaves_the_rest() {
        let dir = repo();
        std::fs::write(dir.join("a.txt"), "one\n").expect("write");
        std::fs::write(dir.join("b.txt"), "two\n").expect("write");
        let files = GitPublish.files(&dir).expect("files");
        assert_eq!(files.iter().map(|f| (f.path.as_str(), f.staged, f.added)).collect::<Vec<_>>(), [("a.txt", false, 1), ("b.txt", false, 1)]);
        GitPublish.commit(&dir, "Add a\n\nBody line", &["a.txt".to_owned()]).expect("commit");
        let left = GitPublish.files(&dir).expect("files");
        assert_eq!(left.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["b.txt"]);
        let log = git(&dir, &["log", "--format=%s%n%b"], None).expect("log");
        assert!(log.starts_with("Add a"), "{log}");
        assert_eq!(GitPublish.commit(&dir, "  ", &["b.txt".to_owned()]), Err(GitError::Failed("The commit message is empty".into())));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
