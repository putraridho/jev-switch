//! The delegate MCP config files sessions leave in the state directory:
//! `mcp-delegate-<pid>.json` (jev-code, one per process) and
//! `mcp-delegate-claude-<key>.json` (jev-claude, one per project folder).

use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::application::ports::Liveness;
use crate::domain::worker::Owner;

use super::process_liveness::ProcLiveness;

/// How long a jev-claude config, which names no process, is kept after it was last written.
const CLAUDE_CONFIG_KEEP: Duration = Duration::from_secs(24 * 60 * 60);

/// Whether the jev-code process `pid` still runs. Only unix can tell; elsewhere every
/// process counts as running, so its config is kept.
pub fn config_owner_alive(pid: u32) -> bool {
    !cfg!(unix) || ProcLiveness.alive(&Owner { pid, start: None })
}

/// Remove the configs in `state_dir` nobody needs: those of a process that is gone, and
/// jev-claude's once older than a day. Best effort: IO errors are ignored.
pub fn remove_stale_delegate_configs(state_dir: &Path, is_alive: &dyn Fn(u32) -> bool, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(state_dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|n| n.strip_prefix("mcp-delegate-")?.strip_suffix(".json")) else { continue };
        let stale = if id.starts_with("claude-") {
            let age = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| now.duration_since(t).ok());
            age.is_some_and(|a| a > CLAUDE_CONFIG_KEEP)
        } else {
            id.bytes().all(|b| b.is_ascii_digit()) && id.parse().is_ok_and(|pid| !is_alive(pid))
        };
        if stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_configs_nobody_needs_are_removed() {
        let dir = jev_testkit::scratch_dir::scratch_dir("orch","stale-configs");
        let now = SystemTime::now();
        let write = |name: &str, age_hours: u64| {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            file.set_modified(now - Duration::from_secs(age_hours * 3600)).unwrap();
        };
        write("mcp-delegate-11.json", 0);
        write("mcp-delegate-22.json", 48);
        write("mcp-delegate-claude-0123456789ab.json", 25);
        write("mcp-delegate-claude-ba9876543210.json", 23);
        write("mcp-delegate-abc.json", 48);
        write("mcp-delegate-+33.json", 48);
        write("audit.jsonl", 48);

        remove_stale_delegate_configs(&dir, &|pid| pid == 22, now);

        let mut left: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["audit.jsonl", "mcp-delegate-+33.json", "mcp-delegate-22.json", "mcp-delegate-abc.json", "mcp-delegate-claude-ba9876543210.json"]);
    }
}
