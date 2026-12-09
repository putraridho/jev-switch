//! Approving a project's `.mcp.json` server for Claude Code: Claude starts a project server only
//! once it is approved, which it keeps as `enabledMcpjsonServers` in the project's
//! `.claude/settings.local.json` (local to this machine, never committed). A server the person
//! added or approved here goes into that list; what else the file holds is kept.

use std::path::{Path, PathBuf};

/// The project's local Claude settings.
pub fn path(project_dir: &Path) -> PathBuf {
    project_dir.join(".claude/settings.local.json")
}

/// Let Claude start the project server `name`. On failure nothing changes.
pub fn approve(project_dir: &Path, name: &str) -> Result<(), String> {
    let file = path(project_dir);
    let mut root = match std::fs::read_to_string(&file) {
        Ok(text) if !text.trim().is_empty() => serde_json::from_str::<serde_json::Value>(&text).map_err(|e| format!("{} is not valid JSON: {e}", file.display()))?,
        Ok(_) => serde_json::json!({}),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
        Err(e) => return Err(format!("could not read {}: {e}", file.display())),
    };
    let Some(obj) = root.as_object_mut() else { return Err(format!("{} is not a JSON object", file.display())) };
    let list = obj.entry("enabledMcpjsonServers").or_insert_with(|| serde_json::json!([]));
    let Some(list) = list.as_array_mut() else { return Err(format!("enabledMcpjsonServers in {} is not a list", file.display())) };
    if list.iter().any(|v| v.as_str() == Some(name)) {
        return Ok(());
    }
    list.push(serde_json::Value::String(name.to_string()));
    let text = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())? + "\n";
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    std::fs::write(&file, text).map_err(|e| format!("could not write {}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approving_adds_the_name_once_and_keeps_the_rest() {
        let dir = std::env::temp_dir().join(format!("jev-mcp-claude-approve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".claude")).unwrap();
        std::fs::write(path(&dir), r#"{"permissions":{"allow":["Bash(ls)"]}}"#).unwrap();
        approve(&dir, "linear").unwrap();
        approve(&dir, "linear").unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path(&dir)).unwrap()).unwrap();
        assert_eq!(v["enabledMcpjsonServers"], serde_json::json!(["linear"]));
        assert_eq!(v["permissions"]["allow"][0], "Bash(ls)");
        std::fs::write(path(&dir), "[1]").unwrap();
        assert!(approve(&dir, "x").is_err());
        assert_eq!(std::fs::read_to_string(path(&dir)).unwrap(), "[1]", "nothing changes on failure");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
