//! A commit on the branch.

use std::sync::Arc;

/// A commit between the base and the branch's head.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Commit {
    /// The full hash.
    pub sha: Arc<str>,
    /// The first line of its message.
    pub title: Arc<str>,
    /// Who wrote it.
    pub author: Arc<str>,
    /// When, in seconds since 1970.
    pub at: i64,
    /// The upstream has it.
    pub pushed: bool,
}

impl Commit {
    /// The short hash, seven letters.
    pub fn short(&self) -> &str {
        &self.sha[..self.sha.len().min(7)]
    }
}

/// The format `git log` is asked for: hash, author, time, title, fields split by 0x1f and
/// commits by 0x1e.
pub const LOG_FORMAT: &str = "%H%x1f%an%x1f%ct%x1f%s%x1e";

/// Reads `git log --format=LOG_FORMAT`, newest first. `unpushed` holds the hashes the upstream
/// doesn't have.
pub fn parse_log(text: &str, unpushed: &[&str]) -> Vec<Commit> {
    text.split('\u{1e}')
        .filter_map(|record| {
            let mut fields = record.trim_start_matches('\n').split('\u{1f}');
            let (sha, author, at, title) = (fields.next()?, fields.next()?, fields.next()?, fields.next()?);
            if sha.is_empty() {
                return None;
            }
            Some(Commit { sha: sha.into(), title: title.into(), author: author.into(), at: at.trim().parse().unwrap_or(0), pushed: !unpushed.contains(&sha) })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_is_read_newest_first_with_pushed_marked() {
        let text = "8115fb9aaaaa\u{1f}Claude\u{1f}1700000300\u{1f}Start without waiting\u{1e}\n6e9d839bbbbb\u{1f}Ridho\u{1f}1700000100\u{1f}Fingerprint requests\u{1e}\n";
        let commits = parse_log(text, &["8115fb9aaaaa"]);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].short(), "8115fb9");
        assert!(!commits[0].pushed);
        assert!(commits[1].pushed);
        assert_eq!((&*commits[1].author, commits[1].at), ("Ridho", 1_700_000_100));
    }

    #[test]
    fn an_empty_log_has_no_commits() {
        assert!(parse_log("", &[]).is_empty());
    }
}
