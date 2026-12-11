//! The words of a commit and a pull request drafted from names alone: no model is asked, so
//! nothing is spent and nothing leaves the computer.

use std::path::Path;

use crate::application::ports::History;
use crate::application::publish::Drafter;
use crate::domain::pull::{draft_from_files, draft_pull_request, CommitDraft, CommitFile, PrDraft};

/// Drafts from the names of the files and the titles of the commits.
#[derive(Clone, Copy, Debug, Default)]
pub struct NameDrafts;

impl Drafter for NameDrafts {
    fn commit(&self, _: &Path, files: &[CommitFile]) -> CommitDraft {
        draft_from_files(files)
    }

    fn pull_request(&self, history: &History, files: usize) -> PrDraft {
        // The history lists the newest first; a description reads oldest first.
        let titles: Vec<String> = history.commits.iter().rev().map(|commit| commit.title.to_string()).collect();
        draft_pull_request(&history.branch.base, &history.branch.name, &titles, files)
    }
}
