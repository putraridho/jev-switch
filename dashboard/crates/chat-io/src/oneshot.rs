//! One isolated call to the user's own `claude` CLI: the prompt on stdin, the answer on
//! stdout, no settings sources, no MCP servers, nothing saved and a time limit. The session
//! title and the side chat both ask through it.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

/// Why a call gave no answer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Failure {
    /// The CLI could not be started (missing, not executable).
    NotStarted,
    /// It ran past the limit and was stopped.
    TimedOut,
    /// It exited with an error; the last line it wrote to stderr, if any.
    Exited(String),
}

/// Runs `bin -p <args> --strict-mcp-config --setting-sources "" --no-session-persistence` in
/// `cwd` with `input` on stdin, and returns its stdout. The child is killed when the call is
/// dropped or runs past `limit`.
pub async fn ask(bin: &str, cwd: &Path, args: &[&str], input: &str, limit: Duration) -> Result<String, Failure> {
    let mut child = tokio::process::Command::new(bin)
        .arg("-p")
        .args(args)
        .args(["--strict-mcp-config", "--setting-sources", "", "--no-session-persistence"])
        .current_dir(cwd)
        // Started from inside another Claude Code session, the CLI would think it is nested.
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_ENTRYPOINT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| Failure::NotStarted)?;
    let mut stdin = child.stdin.take().ok_or(Failure::NotStarted)?;
    let input = input.to_owned();
    let run = async move {
        stdin.write_all(input.as_bytes()).await.ok();
        drop(stdin);
        child.wait_with_output().await
    };
    let output = tokio::time::timeout(limit, run).await.map_err(|_| Failure::TimedOut)?.map_err(|_| Failure::NotStarted)?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let line = err.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").to_owned();
        return Err(Failure::Exited(line));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
