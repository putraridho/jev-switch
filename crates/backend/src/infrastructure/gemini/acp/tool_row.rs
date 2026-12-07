//! How a tool call reads on its row in the transcript.

use serde_json::Value;

/// How a call reads on its tool row: a shell command as `Bash <command>`, whichever field its
/// raw input names it by (`command`, Antigravity's `CommandLine`), so it reads as any other
/// provider's; else the tool's name and its most telling input, or the file its `locations`
/// or diff content names (Antigravity announces an edit by its title, "Edit", and says the
/// file only there). `None` while the call has said nothing beyond its name, and while an
/// edit has named no file yet. Display only: approval never reads a command from here.
pub(super) fn tool_row_summary(call: &Value) -> Option<String> {
    let raw = &call["rawInput"];
    let short = |s: &str| s.chars().take(100).collect::<String>();
    let name = call["name"].as_str().or(call["title"].as_str()).unwrap_or("tool");
    if let Some(command) = raw["command"].as_str().or(raw["CommandLine"].as_str()).filter(|c| !c.trim().is_empty()) {
        return Some(format!("Bash {}", short(command)));
    }
    let telling = ["TargetFile", "AbsolutePath", "SearchPath", "DirectoryPath", "Query", "Url", "file_path", "path", "pattern", "url", "query"]
        .iter()
        .find_map(|k| raw[*k].as_str())
        .filter(|t| !t.trim().is_empty());
    if let Some(t) = telling {
        return Some(format!("{name} {}", short(t)));
    }
    if let Some(path) = named_file(call) {
        return Some(format!("{name} {path}"));
    }
    // An edit waits for its file (it comes in a later update) unless it has finished.
    if call["kind"] == "edit" {
        return None;
    }
    if raw.as_object().is_some_and(|o| !o.is_empty()) {
        return Some(name.to_string());
    }
    call["title"].as_str().filter(|t| !t.trim().is_empty() && Some(*t) != call["name"].as_str()).map(|t| format!("{name} {}", short(t)))
}

/// The file a call names outside its raw input: its first `locations` entry, else the path
/// of a diff in its content.
fn named_file(call: &Value) -> Option<&str> {
    let located = call["locations"].as_array().into_iter().flatten().find_map(|l| l["path"].as_str());
    let diffed = || call["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "diff").find_map(|c| c["path"].as_str());
    located.or_else(diffed).filter(|p| !p.trim().is_empty())
}

/// The first diff in a call's content as (path, removed lines, added lines): ACP's
/// `{"type":"diff","path","oldText","newText"}`, with the lines both sides share left out.
pub(super) fn tool_row_diff(call: &Value) -> Option<(String, Vec<String>, Vec<String>)> {
    let diff = call["content"].as_array()?.iter().find(|c| c["type"] == "diff")?;
    let path = diff["path"].as_str()?.to_string();
    let old: Vec<&str> = diff["oldText"].as_str().unwrap_or("").lines().collect();
    let new: Vec<&str> = diff["newText"].as_str().unwrap_or("").lines().collect();
    let removed = old.iter().filter(|l| !new.contains(l)).map(|l| (*l).to_string()).collect();
    let added = new.iter().filter(|l| !old.contains(l)).map(|l| (*l).to_string()).collect();
    Some((path, removed, added))
}
