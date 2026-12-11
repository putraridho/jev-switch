//! GitHub through the `gh` program, run in the session's folder: whether it is signed in, the
//! pull request of the branch and its checks, creating one and merging it. `gh`'s JSON is read
//! into the domain's types here and goes no further.

use std::path::Path;
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::application::publish::{Hub, HubError};
use crate::domain::pull::{Check, CheckState, Pull, PullRequest, PrDraft, PrState, Review, Standing};

/// The `gh` program.
#[derive(Clone, Copy, Debug, Default)]
pub struct GhCli;

/// What a `gh` run gave: its exit success, output and error text.
struct Ran {
    ok: bool,
    out: String,
    err: String,
}

/// `gh` with `args` in `folder`; `None` when there is no `gh` program.
fn gh(folder: &Path, args: &[&str]) -> Option<Ran> {
    let out = Command::new("gh")
        .args(args)
        .current_dir(folder)
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    Some(Ran { ok: out.status.success(), out: String::from_utf8_lossy(&out.stdout).into_owned(), err: String::from_utf8_lossy(&out.stderr).into_owned() })
}

fn why(ran: &Ran) -> HubError {
    let line = ran.err.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("gh failed");
    HubError(line.trim().to_owned())
}

#[derive(Deserialize)]
struct PrJson {
    number: u32,
    state: String,
    #[serde(rename = "isDraft", default)]
    draft: bool,
    url: String,
    #[serde(rename = "reviewDecision", default)]
    review: Option<String>,
    #[serde(default)]
    mergeable: Option<String>,
}

#[derive(Deserialize)]
struct CheckJson {
    name: String,
    #[serde(default)]
    bucket: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    link: String,
}

/// Reads `gh pr view --json number,state,isDraft,url,reviewDecision,mergeable`.
pub fn parse_request(json: &str) -> Option<PullRequest> {
    let pr: PrJson = serde_json::from_str(json).ok()?;
    let state = match pr.state.as_str() {
        "MERGED" => PrState::Merged,
        "CLOSED" => PrState::Closed,
        _ => PrState::Open,
    };
    let review = match pr.review.as_deref() {
        Some("APPROVED") => Some(Review::Approved),
        Some("CHANGES_REQUESTED") => Some(Review::ChangesRequested),
        _ => None,
    };
    // `gh` doesn't list the files in conflict: 0 says "it conflicts" without a count.
    let conflicts = (pr.mergeable.as_deref() == Some("CONFLICTING")).then_some(0);
    Some(PullRequest { number: pr.number, state, draft: pr.draft, url: pr.url, review, conflicts, merged: None })
}

/// Reads `gh pr checks --json name,bucket,description,link`.
pub fn parse_checks(json: &str) -> Vec<Check> {
    let list: Vec<CheckJson> = serde_json::from_str(json).unwrap_or_default();
    list.into_iter()
        .filter(|check| check.bucket != "skipping")
        .map(|check| Check {
            name: check.name,
            state: match check.bucket.as_str() {
                "pass" => CheckState::Passed,
                "fail" | "cancel" => CheckState::Failed,
                _ => CheckState::Running,
            },
            note: check.description,
            log: (!check.link.is_empty()).then_some(check.link),
        })
        .collect()
}

/// The run's number in a check's link (`.../actions/runs/123/job/456`).
pub fn run_of(link: &str) -> Option<&str> {
    link.split("/runs/").nth(1)?.split('/').next().filter(|run| !run.is_empty() && run.bytes().all(|b| b.is_ascii_digit()))
}

/// The number of a pull request page (`.../pull/48`).
pub fn number_of(url: &str) -> Option<u32> {
    url.trim().rsplit('/').next()?.parse().ok()
}

/// The last `max` bytes of `text`, from a line start.
fn tail(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut from = text.len() - max;
    while !text.is_char_boundary(from) {
        from += 1;
    }
    text[from..].split_once('\n').map_or(&text[from..], |(_, rest)| rest)
}

impl Hub for GhCli {
    fn standing(&self, folder: &Path, branch: &str) -> Standing {
        let Some(auth) = gh(folder, &["auth", "status"]) else { return Standing::Missing };
        if !auth.ok {
            return Standing::SignedOut;
        }
        if !gh(folder, &["repo", "view", "--json", "nameWithOwner"]).is_some_and(|ran| ran.ok) {
            return Standing::NoRemote;
        }
        let Some(view) = gh(folder, &["pr", "view", branch, "--json", "number,state,isDraft,url,reviewDecision,mergeable"]) else { return Standing::Missing };
        if !view.ok {
            return Standing::Ready(None);
        }
        let Some(request) = parse_request(&view.out) else { return Standing::Ready(None) };
        let checks = gh(folder, &["pr", "checks", branch, "--json", "name,bucket,description,link"]).map(|ran| parse_checks(&ran.out)).unwrap_or_default();
        Standing::Ready(Some(Pull { request, checks }))
    }

    fn failing_output(&self, folder: &Path, check: &Check) -> Result<String, HubError> {
        let run = check.log.as_deref().and_then(run_of).ok_or_else(|| HubError("This check has no log to read".to_owned()))?;
        let ran = gh(folder, &["run", "view", run, "--log-failed"]).ok_or_else(|| HubError("gh is not installed".to_owned()))?;
        if !ran.ok {
            return Err(why(&ran));
        }
        Ok(tail(&ran.out, 12 * 1024).to_owned())
    }

    fn create(&self, folder: &Path, draft: &PrDraft, as_draft: bool) -> Result<PullRequest, HubError> {
        let mut args = vec!["pr", "create", "--base", &draft.base, "--head", &draft.head, "--title", &draft.title, "--body", &draft.body];
        if as_draft {
            args.push("--draft");
        }
        let ran = gh(folder, &args).ok_or_else(|| HubError("gh is not installed".to_owned()))?;
        if !ran.ok {
            return Err(why(&ran));
        }
        let url = ran.out.lines().rev().find(|line| line.starts_with("http")).unwrap_or_default().trim().to_owned();
        let number = number_of(&url).ok_or_else(|| HubError("gh did not say which pull request it made".to_owned()))?;
        Ok(PullRequest { number, state: PrState::Open, draft: as_draft, url, review: None, conflicts: None, merged: None })
    }

    fn merge(&self, folder: &Path, number: u32) -> Result<(), HubError> {
        let number = number.to_string();
        let ran = gh(folder, &["pr", "merge", &number, "--merge"]).ok_or_else(|| HubError("gh is not installed".to_owned()))?;
        if ran.ok {
            Ok(())
        } else {
            Err(why(&ran))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pull_request_is_read_from_gh_json() {
        let json = r#"{"number":48,"state":"OPEN","isDraft":true,"url":"https://github.com/a/b/pull/48","reviewDecision":"APPROVED","mergeable":"CONFLICTING"}"#;
        let pr = parse_request(json).expect("a request");
        assert_eq!((pr.number, pr.state, pr.draft, pr.review, pr.conflicts), (48, PrState::Open, true, Some(Review::Approved), Some(0)));
        assert!(parse_request("not json").is_none());
        let merged = parse_request(r#"{"number":1,"state":"MERGED","url":"u","reviewDecision":"","mergeable":"UNKNOWN"}"#).expect("a request");
        assert_eq!((merged.state, merged.review, merged.conflicts), (PrState::Merged, None, None));
    }

    #[test]
    fn checks_fold_gh_buckets_into_three_states() {
        let json = r#"[{"name":"a","bucket":"pass"},{"name":"b","bucket":"pending","link":"https://github.com/a/b/actions/runs/9/job/3"},{"name":"c","bucket":"fail","description":"2 tests failed"},{"name":"d","bucket":"skipping"}]"#;
        let checks = parse_checks(json);
        assert_eq!(checks.iter().map(|c| c.state).collect::<Vec<_>>(), [CheckState::Passed, CheckState::Running, CheckState::Failed]);
        assert_eq!(checks[2].note, "2 tests failed");
        assert_eq!(run_of(checks[1].log.as_deref().unwrap_or_default()), Some("9"));
        assert_eq!(run_of("https://x/y"), None);
    }

    #[test]
    fn the_number_comes_from_the_page_and_a_log_is_cut_to_its_tail() {
        assert_eq!(number_of("https://github.com/a/b/pull/48\n"), Some(48));
        assert_eq!(number_of("https://github.com/a/b"), None);
        assert_eq!(tail("one\ntwo\nthree\n", 8), "three\n");
        assert_eq!(tail("short", 100), "short");
    }
}
