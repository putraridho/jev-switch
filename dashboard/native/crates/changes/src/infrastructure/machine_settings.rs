//! Claude Code's local settings (`.claude/settings.local.json`), where "always allow" keeps its
//! rules, go with a session between your folder and its worktrees: a new worktree starts with
//! your folder's rules, and the rules allowed in a worktree come back to your folder when it is
//! merged or removed. They are the machine's, never the work's, so a merge does not land the
//! file itself (`domain::worktree::MACHINE_FILES`).
//!
//! A rule names a file by its absolute path (`Edit(//home/me/wt/app/src/a.js)`), so the rules
//! are moved from one folder to the other, path and all. Best effort: a file that can't be read
//! or written is left as it is, and one committed to the repository is the repository's, so it
//! is never written.
//!
//! The file is Claude Code's, not ours: besides the lists carried here it holds whatever else
//! Claude Code keeps there (hooks, environment, model), which must come through untouched. So
//! this adapter, and only it, reads the file as untyped JSON.
#![allow(clippy::disallowed_types, clippy::disallowed_macros)]

use std::path::Path;

use serde_json::{Map, Value};

use super::git_cli::Repo;
use crate::domain::worktree::MACHINE_FILES;

/// The lists of rules and folders under `permissions` that are carried.
const LISTS: [&str; 4] = ["allow", "deny", "ask", "additionalDirectories"];

/// `path` as rules spell it: `/` between names (Claude Code compares Windows paths in their POSIX
/// form, `C:\a` as `/c/a`).
fn posix(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    match text.as_bytes() {
        [drive, b':', ..] if drive.is_ascii_alphabetic() => format!("/{}{}", char::from(*drive).to_ascii_lowercase(), text.get(2..).unwrap_or_default()),
        _ => text,
    }
}

/// `text` with every whole mention of the folder `from` (followed by `/`, `)`, a quote or the
/// end) written as `to`; `/home/me/wt` is not a mention inside `/home/me/wt2`.
fn moved(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(from) {
        let after = rest.get(at + from.len()..).unwrap_or_default();
        let whole = after.is_empty() || after.starts_with(['/', ')', '"', '\'']);
        out.push_str(rest.get(..at).unwrap_or_default());
        out.push_str(if whole { to } else { from });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The `permissions` lists of `from` added to those of `into`, each rule written for the folder
/// `to` instead of `from_dir`; what `into` has besides is kept. `None` when nothing is new.
fn merged(from: &Value, into: &Value, from_dir: &str, to_dir: &str) -> Option<Value> {
    let mut out = into.as_object().cloned().unwrap_or_default();
    let theirs = from.get("permissions").and_then(Value::as_object)?;
    let mut ours = out.get("permissions").and_then(Value::as_object).cloned().unwrap_or_else(Map::new);
    let mut changed = false;
    for list in LISTS {
        let Some(items) = theirs.get(list).and_then(Value::as_array) else { continue };
        let mut kept = ours.get(list).and_then(Value::as_array).cloned().unwrap_or_default();
        for item in items.iter().filter_map(Value::as_str) {
            let item = Value::String(moved(item, from_dir, to_dir));
            if !kept.contains(&item) {
                kept.push(item);
                changed = true;
            }
        }
        ours.insert(list.to_owned(), Value::Array(kept));
    }
    changed.then(|| {
        out.insert("permissions".to_owned(), Value::Object(ours));
        Value::Object(out)
    })
}

/// Adds the rules in `from`'s local settings to `to`'s, moved from the one folder to the other.
/// Nothing happens when `from` has none, when `to`'s file is committed to its repository, or
/// when either can't be read as JSON.
pub fn carry(from: &Path, to: &Path) {
    for file in MACHINE_FILES {
        let (source, target) = (from.join(file), to.join(file));
        let Ok(text) = std::fs::read_to_string(&source) else { continue };
        let Ok(theirs) = serde_json::from_str::<Value>(&text) else { continue };
        if (Repo { folder: to }).succeeds(&["ls-files", "--error-unmatch", "--", file]) {
            continue;
        }
        let ours = match std::fs::read_to_string(&target) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(value) => value,
                Err(_) => continue,
            },
            Err(_) => Value::Object(Map::new()),
        };
        let Some(both) = merged(&theirs, &ours, &posix(from), &posix(to)) else { continue };
        let Ok(text) = serde_json::to_string_pretty(&both) else { continue };
        let _ = write_private(&target, &format!("{text}\n"));
    }
}

/// Writes `text` to `path` through a file beside it, readable by its owner only.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let scratch = path.with_extension("json.jev-tmp");
    std::fs::write(&scratch, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&scratch, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&scratch, path)
}

/// Removes the machine's files from `folder` (a worktree about to go, its rules already carried).
pub fn clear(folder: &Path) {
    for file in MACHINE_FILES {
        let _ = std::fs::remove_file(folder.join(file));
        // The `.claude` folder goes too when nothing else is in it.
        if let Some(parent) = folder.join(file).parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_rule_names_the_other_folder_and_only_whole_mentions_move() {
        assert_eq!(moved("Edit(//home/me/wt/src/a.js)", "/home/me/wt", "/home/me/app"), "Edit(//home/me/app/src/a.js)");
        assert_eq!(moved("Edit(//home/me/wt2/a.js)", "/home/me/wt", "/home/me/app"), "Edit(//home/me/wt2/a.js)");
        assert_eq!(moved("Bash(npm test)", "/home/me/wt", "/home/me/app"), "Bash(npm test)");
        assert_eq!(moved("/home/me/wt", "/home/me/wt", "/home/me/app"), "/home/me/app");
        assert_eq!(posix(Path::new("C:\\Users\\a")), "/c/Users/a");
    }

    #[test]
    fn rules_are_added_to_what_is_there_and_the_rest_is_kept() {
        let theirs = json!({"permissions": {"allow": ["Bash(npm test)", "Edit(//wt/src/a.js)"]}, "env": {"X": "1"}});
        let ours = json!({"permissions": {"allow": ["Bash(npm test)"], "deny": ["Bash(rm:*)"]}, "model": "opus"});
        let both = merged(&theirs, &ours, "/wt", "/app").unwrap_or_else(|| panic!("something is new"));
        assert_eq!(both, json!({"permissions": {"allow": ["Bash(npm test)", "Edit(//app/src/a.js)"], "deny": ["Bash(rm:*)"]}, "model": "opus"}));
        assert_eq!(merged(&theirs, &both, "/wt", "/app"), None, "nothing new, nothing written");
        assert_eq!(merged(&json!({"model": "x"}), &ours, "/wt", "/app"), None, "no rules to carry");
    }

    #[test]
    fn carrying_writes_the_rules_into_the_other_folder_and_clear_takes_them_out() {
        let root = std::env::temp_dir().join(format!("changes-machine-{}", std::process::id()));
        let (from, to) = (root.join("wt"), root.join("app"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(from.join(".claude")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::create_dir_all(&to).unwrap_or_else(|e| panic!("{e}"));
        let rule = format!("Edit(/{}/a.js)", posix(&from));
        std::fs::write(from.join(MACHINE_FILES[0]), json!({"permissions": {"allow": [rule]}}).to_string()).unwrap_or_else(|e| panic!("{e}"));
        carry(&from, &to);
        let written: Value = serde_json::from_str(&std::fs::read_to_string(to.join(MACHINE_FILES[0])).unwrap_or_default()).unwrap_or(Value::Null);
        assert_eq!(written, json!({"permissions": {"allow": [format!("Edit(/{}/a.js)", posix(&to))]}}));
        clear(&from);
        assert!(!from.join(".claude").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
