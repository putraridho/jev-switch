//! The move check on temporary git repositories.

use super::run;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Repo {
    dir: PathBuf,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Repo {
    fn new(name: &str) -> Repo {
        let dir = std::env::temp_dir().join(format!("move-check-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let repo = Repo { dir };
        repo.git(&["init", "-q"]);
        repo.write("old.rs", "use super::thing;\nfn one() {}\nfn two() {}\nfn three() {}\nfn four() {}\nfn five() {}\n");
        repo.write("other.rs", "original\n");
        repo.commit();
        repo
    }

    fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .args(args)
            .current_dir(&self.dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap()
            .status;
        assert!(status.success(), "git {args:?}");
    }

    fn write(&self, path: &str, content: &str) {
        std::fs::write(self.dir.join(path), content).unwrap();
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(Path::new(&self.dir).join(path)).unwrap()
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-qm", "fixture"]);
    }

    fn check_move(&self, items: bool) -> (i32, String) {
        self.commit();
        let mut out = Vec::new();
        let code = run(Some(self.dir.clone()), "HEAD", items, &mut out).unwrap();
        (code, String::from_utf8(out).unwrap())
    }
}

#[test]
fn an_item_moved_to_another_file_with_its_callers_rewritten_is_an_item_move() {
    let repo = Repo::new("item-move");
    repo.write("old.rs", "use super::thing;\nfn one() {}\nfn three() {}\nfn four() {}\nfn five() {}\n");
    repo.write("other.rs", "original\n//! The new home.\nfn two() {}\nlet x = crate::shared::Id::A;\n");
    repo.check_move(false);
    repo.write("other.rs", "original\n//! The new home.\nfn two() {}\nlet x = crate::backend::Id::A;\n");
    repo.commit();
    repo.write("other.rs", "original\n//! The new home.\nfn two() {}\nlet x = crate::shared::Id::A;\n");
    assert_eq!(repo.check_move(true).0, 0);
}

#[test]
fn an_item_changed_on_the_way_is_not_an_item_move() {
    let repo = Repo::new("item-changed");
    repo.write("old.rs", "use super::thing;\nfn one() {}\nfn three() {}\nfn four() {}\nfn five() {}\n");
    repo.write("other.rs", "original\nfn two_changed() {}\n");
    let (code, out) = repo.check_move(true);
    assert_eq!(code, 1);
    assert!(out.contains("fn two_changed()"), "{out}");
}

#[test]
fn pure_rename() {
    let repo = Repo::new("rename");
    repo.git(&["mv", "old.rs", "new.rs"]);
    assert_eq!(repo.check_move(false).0, 0);
}

#[test]
fn changed_line_fails() {
    let repo = Repo::new("changed");
    repo.git(&["mv", "old.rs", "new.rs"]);
    repo.write("new.rs", &repo.read("new.rs").replace("fn one() {}", "fn changed() {}"));
    let (code, out) = repo.check_move(false);
    assert_eq!(code, 1);
    assert!(out.contains("fn changed()"), "{out}");
}

#[test]
fn use_and_visibility_changes_pass() {
    let repo = Repo::new("visibility");
    repo.git(&["mv", "old.rs", "new.rs"]);
    repo.write("new.rs", &repo.read("new.rs").replace("use super::thing;", "use crate::thing;").replace("fn one()", "pub(crate) fn one()"));
    assert_eq!(repo.check_move(false).0, 0);
}

#[test]
fn extra_modified_file_fails() {
    let repo = Repo::new("extra");
    repo.git(&["mv", "old.rs", "new.rs"]);
    repo.write("other.rs", "changed\n");
    let (code, out) = repo.check_move(false);
    assert_eq!(code, 1);
    assert!(out.contains("other.rs"), "{out}");
}

#[test]
fn scaffold_addition_allowed_other_addition_fails() {
    let repo = Repo::new("scaffold");
    repo.write("lib.rs", "anything\n");
    repo.write("unexpected.rs", "anything\n");
    let (code, out) = repo.check_move(false);
    assert_eq!(code, 1);
    assert!(out.contains("lib.rs: not a move: added/deleted"), "{out}");
    assert!(out.contains("unexpected.rs: not a move: added/deleted"), "{out}");
}

#[test]
fn split_lines_matches_python() {
    assert_eq!(super::split_lines("a\r\nb\rc\x0cd\n", false), ["a", "b", "c", "d"]);
    assert_eq!(super::split_lines("a\n\nb", false), ["a", "", "b"]);
}

#[test]
fn split_lines_can_keep_the_line_breaks() {
    assert_eq!(super::split_lines("a\r\nb\nc", true), ["a\r\n", "b\n", "c"]);
}
