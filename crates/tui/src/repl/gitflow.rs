//! `/commit` and `/pr`: the agent is asked to do the git work, with a prompt that says what
//! a good commit and a good pull request are in this repository. The prompts are pure, so
//! what they promise (never push without being told, never commit secrets) is a unit test.
//! Each opens with a [`Sheet`](crate::render::sheet::Sheet) saying what it is about to do.

use std::path::Path;

use crate::render::look::Look;
use crate::render::sheet::{self, Sheet};
use crate::render::text::count;
use crate::repl::session::Repl;

use jev_shared::infrastructure::git_guard::no_repo_programs;
use std::process::{Command, Stdio};

/// The branches a pull request is never opened from.
const TRUNKS: [&str; 3] = ["main", "master", "trunk"];

/// The checked-out branch of `dir`; `None` outside a repository or on a detached head.
pub fn current_branch(dir: &Path) -> Option<String> {
    let out = Command::new("git").args(no_repo_programs(dir)).args(["symbolic-ref", "--short", "-q", "HEAD"]).current_dir(dir).stderr(Stdio::null()).output().ok()?;
    let name = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !name.is_empty()).then_some(name)
}

/// The paths `git status` reports as changed in `dir` (staged, unstaged or untracked); empty
/// outside a repository.
pub fn changed_files(dir: &Path) -> Vec<String> {
    let Ok(out) = Command::new("git").args(no_repo_programs(dir)).args(["status", "--porcelain", "-uall"]).current_dir(dir).stderr(Stdio::null()).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.get(3..))
        .map(|p| p.rsplit(" -> ").next().unwrap_or(p).trim_matches('"').to_string())
        .collect()
}

/// `/commit`'s card: how many files, the person's words about the change behind the rule,
/// and the files. It runs straight away, so it offers no keys.
pub fn commit_card(files: &[String], hint: Option<&str>, width: usize, lk: &Look) -> Vec<String> {
    let right = if files.is_empty() { "nothing changed".to_string() } else { count(files.len(), "file") };
    let card = Sheet {
        title: "commit",
        right,
        about: Some("written in this repo's message style".into()),
        body: hint.map(|h| vec![h.to_string()]).unwrap_or_default(),
        files: files.to_vec(),
        ..Sheet::default()
    };
    sheet::sheet(&card, width, lk)
}

/// `/pr`'s card: where the branch goes, and the branch made first when the repository is on a
/// trunk or a detached head.
pub fn pr_card(base: Option<&str>, branch: Option<&str>, task: Option<&str>, width: usize, lk: &Look) -> Vec<String> {
    let base = base.unwrap_or("default branch");
    let first = match branch {
        Some(b) if is_trunk(b) => Some(format!("{b} cannot open a pull request: {} comes first", task.map_or_else(|| "jev/work".to_string(), branch_slug))),
        Some(_) => None,
        None => Some("detached head: a branch comes first".to_string()),
    };
    let card = Sheet {
        title: "pr",
        right: format!("{} → {base}", branch.unwrap_or("HEAD")),
        about: Some("titled and described from the branch's commits; pushed only through gh".into()),
        body: first.into_iter().collect(),
        ..Sheet::default()
    };
    sheet::sheet(&card, width, lk)
}

impl Repl {
    /// Print a card above the turn it opens, followed by a blank line.
    pub(super) fn show_card(&self, rows: &[String]) {
        rows.iter().for_each(|r| self.console.out(r));
        self.console.out("");
    }

    /// Open `/commit` with its card.
    pub(super) fn commit_opening(&self, hint: Option<&str>) {
        let width = sheet::sheet_width(self.console.width());
        self.show_card(&commit_card(&changed_files(self.engine.dir()), hint, width, &Look::new(self.out_style())));
    }

    /// Open `/pr` with its card.
    pub(super) fn pr_opening(&self, base: Option<&str>, branch: Option<&str>, task: Option<&str>) {
        let width = sheet::sheet_width(self.console.width());
        self.show_card(&pr_card(base, branch, task, width, &Look::new(self.out_style())));
    }
}

pub fn is_trunk(branch: &str) -> bool {
    TRUNKS.contains(&branch)
}

/// A branch name made of a task's words: `jev/fix-the-parser`. Lowercase ASCII words joined
/// by dashes, at most 40 characters, never ending in a dash; `jev/work` for a task with no
/// usable words.
pub fn branch_slug(task: &str) -> String {
    let mut slug = String::new();
    for word in task.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
        let next = if slug.is_empty() { word.to_ascii_lowercase() } else { format!("{slug}-{}", word.to_ascii_lowercase()) };
        if next.len() > 40 {
            break;
        }
        slug = next;
    }
    if slug.is_empty() {
        slug = "work".to_string();
    }
    format!("jev/{slug}")
}

/// `/commit [message hint]`.
pub fn commit_prompt(hint: Option<&str>) -> String {
    let mut prompt = "Commit the current changes in this repository. Run `git status` and `git diff HEAD` to see them, and \
`git log -n 10 --oneline` to learn how this repository words its commit messages. Stage files by name (never `git add -A` \
blindly) and leave out anything that looks like a secret, a key, a `.env` file or a build artifact; say so if you left \
something out. If the changes are about more than one thing, make one commit per thing. Write each message in the \
repository's own style: a short subject saying what changed, and a body saying why when it is not obvious. Do not push, \
do not amend or rewrite earlier commits, and do not skip hooks. Finish by showing `git log -n 3 --oneline`."
        .to_string();
    if let Some(h) = hint {
        prompt.push_str(&format!(" The person says about the change: {h}."));
    }
    prompt
}

/// `/pr [base]`: `branch` is where the repository is now, `task` the person's latest request.
pub fn pr_prompt(base: Option<&str>, branch: Option<&str>, task: Option<&str>) -> String {
    let base = base.unwrap_or("the default branch (main or master)");
    let mut prompt = format!(
        "Prepare a pull request against {base}. Run `git status`, `git log {base}..HEAD --oneline` and `git diff {base}...HEAD` \
to see what the branch changes (use `git merge-base` if the range fails). "
    );
    match branch {
        Some(b) if is_trunk(b) => {
            let name = task.map_or_else(|| "jev/work".to_string(), branch_slug);
            prompt.push_str(&format!("The repository is on `{b}`, which a pull request cannot come from: create the branch `{name}` first (`git switch -c {name}`), carrying the uncommitted changes onto it, and commit them there. "));
        }
        Some(_) => prompt.push_str("Commit any uncommitted work on this branch first, in the repository's commit style. "),
        None => prompt.push_str("The repository is on a detached head: create a branch for it first. "),
    }
    prompt.push_str(
        "Then write the pull request: a title under 70 characters, and a body with a short summary of what changed and why, \
how it was tested, and anything a reviewer should look at first. Never put secrets or local paths in it. If the `gh` \
command is available and signed in, push the branch and open the pull request with `gh pr create`, and print its URL. \
If it is not, do not push: print the title and body so the person can open it themselves.",
    );
    prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_short_lowercase_words_with_a_fallback() {
        assert_eq!(branch_slug("Fix the Parser, please!"), "jev/fix-the-parser-please");
        assert_eq!(branch_slug("  ✓✓ "), "jev/work");
        assert_eq!(branch_slug(""), "jev/work");
        let long = branch_slug(&"word ".repeat(30));
        assert!(long.len() <= "jev/".len() + 40 && !long.ends_with('-'), "{long}");
        assert_eq!(branch_slug("über cool"), "jev/ber-cool", "non-ASCII letters separate words");
    }

    #[test]
    fn the_commit_prompt_never_pushes_or_rewrites_and_carries_the_hint() {
        let p = commit_prompt(Some("the parser fix"));
        assert!(p.contains("Do not push") && p.contains("do not amend") && p.contains("secret"), "{p}");
        assert!(p.ends_with("the parser fix."), "{p}");
        assert!(!commit_prompt(None).contains("The person says"));
    }

    #[test]
    fn the_pr_prompt_branches_off_a_trunk_and_pushes_only_through_gh() {
        let on_main = pr_prompt(None, Some("main"), Some("Fix the parser"));
        assert!(on_main.contains("`git switch -c jev/fix-the-parser`"), "{on_main}");
        let on_feature = pr_prompt(Some("develop"), Some("feat/x"), None);
        assert!(on_feature.contains("against develop") && !on_feature.contains("git switch -c"), "{on_feature}");
        assert!(pr_prompt(None, None, None).contains("detached head"));
        for p in [&on_main, &on_feature] {
            assert!(p.contains("`gh pr create`") && p.contains("do not push"), "{p}");
        }
    }

    fn plain() -> Look {
        Look::with(crate::render::Style::off(), crate::render::ColorDepth::TrueColor, crate::render::look::DARK)
    }

    #[test]
    fn the_commit_card_counts_files_and_carries_the_hint() {
        let files = vec!["src/importer.rs".to_string(), "tests/importer.rs".to_string()];
        assert_eq!(
            commit_card(&files, Some("retry fetches"), 40, &plain()),
            [
                "━━ COMMIT ━━━━━━━━━━━━━━━━━━━━━━ 2 files",
                "written in this repo's message style",
                "┊ retry fetches",
                "src/importer.rs  tests/importer.rs",
            ]
        );
        assert!(commit_card(&[], None, 40, &plain())[0].ends_with(" nothing changed"));
    }

    #[test]
    fn the_pr_card_names_the_branch_made_first() {
        let rows = pr_card(None, Some("main"), Some("Fix the parser"), 60, &plain());
        assert!(rows[0].starts_with("━━ PR ━") && rows[0].ends_with(" main → default branch"), "{rows:?}");
        assert_eq!(rows[2], "┊ main cannot open a pull request: jev/fix-the-parser comes");
        let feature = pr_card(Some("develop"), Some("feat/x"), None, 60, &plain());
        assert!(feature[0].ends_with(" feat/x → develop") && feature.len() == 2, "{feature:?}");
        assert!(pr_card(None, None, None, 60, &plain())[2].contains("detached head"));
    }

    #[test]
    fn the_branch_of_a_real_repository_and_of_a_plain_folder() {
        let dir = std::env::temp_dir().join(format!("jev-gitflow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(current_branch(&dir), None, "not a repository");
        assert!(changed_files(&dir).is_empty());
        let ok = Command::new("git").args(["init", "-q", "-b", "trunk"]).current_dir(&dir).status().is_ok_and(|s| s.success());
        if ok {
            assert_eq!(current_branch(&dir).as_deref(), Some("trunk"));
            assert!(is_trunk("trunk") && !is_trunk("feat/x"));
            std::fs::write(dir.join("new.rs"), "x").unwrap();
            assert_eq!(changed_files(&dir), ["new.rs"]);
        }
    }
}
