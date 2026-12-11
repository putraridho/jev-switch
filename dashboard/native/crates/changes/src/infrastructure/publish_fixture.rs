//! The design's samples for the Branch block's commit, push and pull request: B1 to B6 draw a
//! branch "claude/dark-mode-toggle" with PR #48 in each of its stages. Nothing here touches
//! git or GitHub; what the block asks for is recorded, so a test can read it.

use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::application::ports::{GitError, History};
use crate::application::publish::{Drafter, Hub, HubError, Publish, Opened, PublishPorts};
use crate::domain::pull::{Check, CheckState, CommitDraft, CommitFile, Fix, PrDraft, PrState, Pull, PullRequest, Review, Standing};

/// Which stage of the pull request a sample draws.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrSample {
    /// PR #48 with a failing check (B1).
    Failing,
    /// Pushed, no pull request.
    NoPr,
    /// Checks running, a draft.
    Running,
    /// The agent is fixing the failing check, try 1 of 2.
    Fixing,
    /// Approved, every check passed.
    Passed,
    /// Conflicts with main.
    Conflict,
    /// Merged two hours ago.
    Merged,
    /// `gh` isn't signed in.
    SignedOut,
}

impl PrSample {
    /// The sample `name` names (`--pr <name>`).
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "failing" => Self::Failing,
            "nopr" => Self::NoPr,
            "running" => Self::Running,
            "fixing" => Self::Fixing,
            "passed" => Self::Passed,
            "conflict" => Self::Conflict,
            "merged" => Self::Merged,
            "signedout" => Self::SignedOut,
            _ => return None,
        })
    }
}

fn checks(passed: usize, running: usize, failed: bool) -> Vec<Check> {
    let mut list: Vec<Check> = (0..passed).map(|i| Check { name: format!("check-{i}"), state: CheckState::Passed, note: String::new(), log: None }).collect();
    list.extend((0..running).map(|i| Check { name: format!("build-{i}"), state: CheckState::Running, note: String::new(), log: None }));
    if failed {
        list.push(Check { name: "engine-tests".into(), state: CheckState::Failed, note: "2 tests failed · 4m".into(), log: Some("https://github.com/jev/jev-switch/actions/runs/1/job/2".into()) });
    }
    list
}

fn request() -> PullRequest {
    PullRequest { number: 48, state: PrState::Open, draft: false, url: "https://github.com/jev/jev-switch/pull/48".into(), review: None, conflicts: None, merged: None }
}

/// What GitHub says in `sample`.
fn standing(sample: PrSample) -> Standing {
    let pull = |request: PullRequest, checks: Vec<Check>| Standing::Ready(Some(Pull { request, checks }));
    match sample {
        PrSample::Failing | PrSample::Fixing => pull(request(), checks(7, 1, true)),
        PrSample::NoPr => Standing::Ready(None),
        PrSample::Running => pull(PullRequest { draft: true, ..request() }, checks(4, 5, false)),
        PrSample::Passed => pull(PullRequest { review: Some(Review::Approved), ..request() }, checks(9, 0, false)),
        PrSample::Conflict => pull(PullRequest { conflicts: Some(2), ..request() }, checks(9, 0, false)),
        PrSample::Merged => pull(PullRequest { state: PrState::Merged, merged: Some("2h ago".into()), ..request() }, checks(9, 0, false)),
        PrSample::SignedOut => Standing::SignedOut,
    }
}

impl Opened {
    /// The state `--pr-open <name>` names.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "commit" => Self::Commit,
            "pr" => Self::Pr,
            "merge" => Self::Merge,
            _ => return None,
        })
    }
}

/// What the block asked of git, in order ("commit a.rs", "push").
type Calls = Arc<Mutex<Vec<String>>>;

/// Git that changes nothing: the files of the commit card, and a record of the calls.
#[derive(Clone, Default)]
pub struct DesignPublish {
    /// The calls, for a test.
    pub calls: Calls,
}

impl Publish for DesignPublish {
    fn files(&self, _: &Path) -> Result<Vec<CommitFile>, GitError> {
        Ok(vec![
            CommitFile { path: "screens/Settings.svelte".into(), staged: true, added: 14, removed: 2, ticked: true },
            CommitFile { path: "stores/settings.svelte.ts".into(), staged: false, added: 6, removed: 0, ticked: true },
        ])
    }

    fn commit(&self, _: &Path, message: &str, paths: &[String]) -> Result<(), GitError> {
        if message.trim().is_empty() || paths.is_empty() {
            return Err(GitError::Failed("Nothing to commit".into()));
        }
        self.calls.lock().map_err(|_| GitError::Failed("poisoned".into()))?.push(format!("commit {}", paths.join(" ")));
        Ok(())
    }

    fn push(&self, _: &Path) -> Result<(), GitError> {
        self.calls.lock().map_err(|_| GitError::Failed("poisoned".into()))?.push("push".into());
        Ok(())
    }
}

/// GitHub as the design draws it.
#[derive(Clone)]
pub struct DesignHub {
    sample: PrSample,
    /// The calls, for a test.
    pub calls: Calls,
}

impl DesignHub {
    /// GitHub in `sample`.
    pub fn new(sample: PrSample) -> Self {
        Self { sample, calls: Calls::default() }
    }
}

impl Hub for DesignHub {
    fn standing(&self, _: &Path, _: &str) -> Standing {
        standing(self.sample)
    }

    fn failing_output(&self, _: &Path, check: &Check) -> Result<String, HubError> {
        // The design says "sends 3.1k": about 12,400 characters of failing output.
        let line = format!("  FAIL  {} > keeps the choice after reload\n", check.name);
        Ok(line.repeat(12_400 / line.len() + 1)[..12_400].to_owned())
    }

    fn create(&self, _: &Path, draft: &PrDraft, as_draft: bool) -> Result<PullRequest, HubError> {
        self.calls.lock().map_err(|_| HubError("poisoned".into()))?.push(format!("create {} {}", draft.title, if as_draft { "draft" } else { "ready" }));
        Ok(PullRequest { draft: as_draft, ..request() })
    }

    fn merge(&self, _: &Path, number: u32) -> Result<(), HubError> {
        self.calls.lock().map_err(|_| HubError("poisoned".into()))?.push(format!("merge {number}"));
        Ok(())
    }
}

/// The drafts of the design's commit and pull request cards.
#[derive(Clone, Copy, Debug, Default)]
pub struct DesignDrafts;

impl Drafter for DesignDrafts {
    fn commit(&self, _: &Path, _: &[CommitFile]) -> CommitDraft {
        CommitDraft {
            subject: "Add a dark-mode toggle to Settings".into(),
            body: "The Theme control uses the composer's segmented control\n(System, Light, Dark). System is the default for new installs.".into(),
            by: Some(("Claude Haiku 5.5".into(), 600)),
        }
    }

    fn pull_request(&self, history: &History, files: usize) -> PrDraft {
        PrDraft {
            base: history.branch.base.clone(),
            head: history.branch.name.clone(),
            title: "Add a dark-mode toggle to Settings".into(),
            body: "Adds System, Light and Dark to Settings › Appearance using the segmented control. System is the default. Fixes the launch flicker by reading the theme before first paint.\nTests: pnpm test --filter settings (8 passed).".into(),
            commits: 3,
            files: files.max(2),
        }
    }
}

/// The design's ports for `sample`.
pub fn ports(sample: PrSample) -> PublishPorts {
    PublishPorts {
        publish: Arc::new(DesignPublish::default()),
        hub: Arc::new(DesignHub::new(sample)),
        drafts: Arc::new(DesignDrafts),
        fix: if sample == PrSample::Fixing { Fix { active: true, tries: 1, ..Fix::default() } } else { Fix::default() },
        opened: Opened::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_sample_has_its_stage() {
        use crate::domain::pull::Stage;
        let stage = |sample| match standing(sample) {
            Standing::Ready(Some(pull)) => Some(pull.stage(&if sample == PrSample::Fixing { Fix { active: true, tries: 1, auto: false } } else { Fix::default() })),
            _ => None,
        };
        assert_eq!(stage(PrSample::Failing), Some(Stage::Failing));
        assert_eq!(stage(PrSample::Fixing), Some(Stage::Fixing(1)));
        assert_eq!(stage(PrSample::Running), Some(Stage::Running));
        assert_eq!(stage(PrSample::Passed), Some(Stage::Passed));
        assert_eq!(stage(PrSample::Conflict), Some(Stage::Conflict));
        assert_eq!(stage(PrSample::Merged), Some(Stage::Merged));
        assert_eq!(stage(PrSample::NoPr), None);
        assert_eq!(standing(PrSample::SignedOut), Standing::SignedOut);
        assert_eq!(PrSample::parse("failing"), Some(PrSample::Failing));
        assert_eq!(PrSample::parse("x"), None);
    }

    #[test]
    fn the_fake_records_and_refuses_what_the_real_one_would() {
        let publish = DesignPublish::default();
        assert!(publish.commit(Path::new("."), " ", &["a".into()]).is_err());
        assert!(publish.commit(Path::new("."), "m", &["a".into()]).is_ok());
        assert!(publish.push(Path::new(".")).is_ok());
        assert_eq!(*publish.calls.lock().map(|c| c.clone()).unwrap_or_default(), ["commit a", "push"]);
        let hub = DesignHub::new(PrSample::Failing);
        let failing = Check { name: "engine-tests".into(), state: CheckState::Failed, note: String::new(), log: None };
        assert_eq!(hub.failing_output(Path::new("."), &failing).map(|text| crate::domain::pull::sends(text.len())), Ok("sends 3.1k".to_owned()));
    }
}
