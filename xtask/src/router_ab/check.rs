//! Run a task's hidden tests and decide pass or fail from what libtest printed.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::task::Check;
use crate::baseline::run_timed;

const CHECK_TIMEOUT: Duration = Duration::from_secs(40 * 60);

/// Whether every named test ran and passed, and why not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub passed: bool,
    pub why: String,
}

impl Verdict {
    fn fail(why: impl Into<String>) -> Self {
        Self { passed: false, why: why.into() }
    }
}

/// How each test named in `wanted` ended in libtest's output: the first that did not pass decides.
pub fn judge(output: &str, wanted: &[String]) -> Verdict {
    for name in wanted {
        let line = output.lines().filter_map(|l| l.trim().strip_prefix("test ")).find(|l| {
            let path = l.split(" ... ").next().unwrap_or("");
            path == name || path.ends_with(&format!("::{name}"))
        });
        match line.and_then(|l| l.rsplit(" ... ").next()) {
            Some("ok") => {}
            Some(result) => return Verdict::fail(format!("{name}: {result}")),
            None => return Verdict::fail(format!("{name} did not run")),
        }
    }
    Verdict { passed: true, why: String::new() }
}

/// Run every check in `dir`, building into `target`.
pub fn run(checks: &[Check], dir: &Path, target: &Path) -> Verdict {
    for check in checks {
        let mut command = Command::new("cargo");
        command.args(["test", "-p", &check.package, "--lib", "--"]).args(&check.tests).env("CARGO_TARGET_DIR", target).env("RUST_BACKTRACE", "0");
        let done = match run_timed(&mut command, dir, CHECK_TIMEOUT) {
            Ok(Some(done)) => done,
            Ok(None) => return Verdict::fail("tests timed out"),
            Err(e) => return Verdict::fail(format!("could not run cargo: {e}")),
        };
        if done.stderr.contains("error[E") || done.stderr.contains("error: could not compile") {
            return Verdict::fail(format!("{} does not compile", check.package));
        }
        let verdict = judge(&done.stdout, &check.tests);
        if !verdict.passed {
            return verdict;
        }
    }
    Verdict { passed: true, why: String::new() }
}
