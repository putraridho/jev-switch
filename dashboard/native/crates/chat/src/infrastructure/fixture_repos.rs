//! The design's samples of a session across two repositories (`MultiRepo.tsx`): the Flashboard
//! app and the sync server it talks to, on one branch. Adding, taking out and merging change
//! the samples as the real thing would, so the screen can be driven without repositories.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use changes::application::repos::MergedAll;
use changes::application::worktrees::{Merged, WorktreeError};
use changes::domain::repos::{MultiChoosing, MultiMerge, MultiView, RepoRow, RowPhase};
use changes::domain::worktree::{MergeChoice, Where};

use crate::application::repos::Repositories;
use crate::application::worktree::{Done, Frame};

/// The branch the samples work on.
pub const BRANCH: &str = "feat/sync-theme-across-devices";

struct State {
    folders: Vec<String>,
    choice: Where,
    bring: bool,
    rows: Vec<RepoRow>,
}

/// The samples' repositories, for a multi-repository frame.
pub struct SampleRepos {
    frame: Option<Frame>,
    state: RefCell<State>,
}

fn rows(behind: bool) -> Vec<RepoRow> {
    let sync = if behind { RowPhase::Behind { commits: 0, uncommitted: 3, moved: 2, file: "src/routes/prefs.rs".into() } } else { RowPhase::Working { commits: 0, uncommitted: 3 } };
    vec![RepoRow { name: "jev-switch".into(), phase: RowPhase::Working { commits: 1, uncommitted: 2 }, added: 12, removed: 3 }, RepoRow { name: "jev-sync".into(), phase: sync, added: 38, removed: 0 }]
}

impl SampleRepos {
    /// The samples for `frame`; a frame that is not a multi-repository one has one repository.
    pub fn new(frame: Option<Frame>) -> Rc<Self> {
        let multi = matches!(frame, Some(Frame::Multi | Frame::MultiMenu | Frame::MultiMerge | Frame::MultiMergeBehind));
        let new = frame == Some(Frame::MultiNew);
        let state = State {
            folders: if new { vec!["~/src/jev-switch".into(), "~/src/jev-sync".into()] } else { Vec::new() },
            choice: Where::Worktree,
            bring: false,
            rows: if multi { rows(frame == Some(Frame::MultiMergeBehind)) } else { Vec::new() },
        };
        Rc::new(Self { frame, state: RefCell::new(state) })
    }
}

fn ready<T: Send + 'static>(result: Result<T, WorktreeError>) -> Done<T, WorktreeError> {
    Box::pin(std::future::ready(result))
}

impl Repositories for SampleRepos {
    fn view(&self) -> Option<MultiView> {
        let state = self.state.borrow();
        (state.rows.len() > 1).then(|| MultiView { branch: BRANCH.into(), base: "main".into(), rows: state.rows.clone(), own: true })
    }

    fn choosing(&self) -> Option<MultiChoosing> {
        let state = self.state.borrow();
        (state.folders.len() > 1).then(|| MultiChoosing { folders: state.folders.clone(), choice: state.choice, base: "main".into(), bring: Some((3, state.bring)) })
    }

    fn choose(&self, choice: Where) {
        self.state.borrow_mut().choice = choice;
    }

    fn toggle_bring(&self) {
        let mut state = self.state.borrow_mut();
        state.bring = !state.bring;
    }

    fn can_add(&self) -> bool {
        self.frame.is_some()
    }

    fn add(&self, folder: PathBuf) -> Done<(), WorktreeError> {
        let mut state = self.state.borrow_mut();
        let name = changes::domain::repos::repo_name(&folder);
        if state.rows.is_empty() {
            if state.folders.is_empty() {
                state.folders.push("~/src/jev-switch".into());
            }
            state.folders.push(folder.display().to_string());
        } else {
            state.rows.push(RepoRow { name, phase: RowPhase::Working { commits: 0, uncommitted: 0 }, added: 0, removed: 0 });
        }
        ready(Ok(()))
    }

    fn take_out(&self, i: usize) -> Done<(), WorktreeError> {
        let mut state = self.state.borrow_mut();
        if !state.rows.is_empty() && i > 0 && i < state.rows.len() {
            state.rows.remove(i);
        } else if i > 0 && i < state.folders.len() {
            state.folders.remove(i);
        }
        ready(Ok(()))
    }

    fn merge_sheet(&self) -> Option<MultiMerge> {
        MultiMerge::of(&self.view()?)
    }

    fn merge(&self, ticked: Vec<String>, choice: MergeChoice, remove: bool) -> Done<MergedAll, WorktreeError> {
        let outcome = |_: &String| if choice == MergeChoice::PullRequest { Merged::Pushed { url: None } } else { Merged::Landed { removed: remove } };
        ready(Ok(MergedAll::Each(ticked.iter().map(|name| (name.clone(), Ok(outcome(name)))).collect())))
    }

    fn folder(&self, i: usize) -> Option<PathBuf> {
        let state = self.state.borrow();
        state.rows.get(i).map(|row| PathBuf::from(format!("/home/r/.local/state/jev-router/worktrees/{}/sync-theme-across-devices", row.name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_multi_frames_have_two_repositories_and_the_others_one() {
        assert_eq!(SampleRepos::new(Some(Frame::Multi)).view().map(|v| v.rows.len()), Some(2));
        assert!(SampleRepos::new(Some(Frame::Branch)).view().is_none());
        assert_eq!(SampleRepos::new(Some(Frame::MultiNew)).choosing().map(|c| c.folders.len()), Some(2));
        let behind = SampleRepos::new(Some(Frame::MultiMergeBehind)).merge_sheet().unwrap();
        assert_eq!(behind.blocked().map(|r| r.name.as_str()), Some("jev-sync"));
    }

    #[test]
    fn taking_a_repository_out_leaves_one_and_the_block_goes_back_to_the_branch_block() {
        let repos = SampleRepos::new(Some(Frame::Multi));
        drop(repos.take_out(1));
        assert!(repos.view().is_none());
    }
}
