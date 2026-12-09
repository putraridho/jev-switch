//! Changing an MCP server through the provider that holds it: the project's `.mcp.json` is
//! edited here, a Claude or Codex server with that provider's own `mcp remove` / `mcp login`
//! command. Shared by `/mcp` in the terminal and Flashboard's MCP settings, so both refuse
//! and explain the same way.

use std::path::Path;
use std::process::{Command, ExitStatus};

use super::mcp_discovery::McpScope;
use super::mcp_project_file;
use jev_shared::infrastructure::env_file;

/// The provider CLI that manages `scope`'s servers (`$CLAUDE_BIN` / `$CODEX_BIN` or the
/// plain name); `None` for a scope without such a command.
pub fn provider_bin(scope: McpScope) -> Option<String> {
    let (var, default) = match scope {
        McpScope::Claude => ("CLAUDE_BIN", "claude"),
        McpScope::Codex => ("CODEX_BIN", "codex"),
        McpScope::Project | McpScope::Gemini | McpScope::Orchestrate => return None,
    };
    Some(env_file::lookup(var).unwrap_or_else(|| default.into()))
}

/// Why `scope` has no remove command, in words; `None` when it has one.
fn no_remove(scope: McpScope) -> Option<&'static str> {
    match scope {
        McpScope::Gemini => Some("edit ~/.gemini/config/mcp_config.json: gemini has no remove command"),
        McpScope::Orchestrate => Some("it is built in: /orchestrate off turns it off"),
        McpScope::Project | McpScope::Claude | McpScope::Codex => None,
    }
}

/// A server name a CLI would read as an option is refused.
fn plain_name(bin: &str, server: &str) -> Result<(), String> {
    if server.starts_with('-') {
        return Err(format!("`{bin}` cannot take a name starting with `-`"));
    }
    Ok(())
}

/// `<provider> mcp remove <server>`, run in the project folder (where its local servers are).
pub fn remove_command(scope: McpScope, project_dir: &Path, server: &str) -> Result<Command, String> {
    if let Some(why) = no_remove(scope) {
        return Err(why.to_string());
    }
    if scope == McpScope::Claude && server.starts_with("plugin:") {
        return Err("it comes from a Claude plugin: turn the plugin off in Claude Code".to_string());
    }
    if scope == McpScope::Claude && server.starts_with("claude.ai ") {
        return Err("it is a claude.ai connector: remove it in your claude.ai connector settings".to_string());
    }
    let bin = provider_bin(scope).ok_or_else(|| format!("{scope} servers are edited in their file"))?;
    plain_name(&bin, server)?;
    let mut cmd = Command::new(&bin);
    cmd.args(["mcp", "remove", server]).current_dir(project_dir);
    Ok(cmd)
}

/// `<provider> mcp login <server>`: only Claude and Codex can sign in to a server.
pub fn login_command(scope: McpScope, server: &str) -> Result<Command, String> {
    let bin = provider_bin(scope).ok_or_else(|| format!("{scope} has no MCP login command."))?;
    plain_name(&bin, server)?;
    let mut cmd = Command::new(&bin);
    cmd.args(["mcp", "login", server]);
    Ok(cmd)
}

/// What a provider command's exit means, in words.
pub fn command_result(cmd: &Command, verb: &str, status: std::io::Result<ExitStatus>) -> Result<(), String> {
    let bin = cmd.get_program().to_string_lossy().into_owned();
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("`{bin} mcp {verb}` exited with {:?}", s.code())),
        Err(e) => Err(format!("failed to run `{bin}`: {e}")),
    }
}

/// Removes `server` from `scope`: from the project's `.mcp.json` here, else with the
/// provider's command, which `run` starts (the terminal hands it the screen; the desktop
/// runs it without one). On failure nothing changes.
pub fn remove(
    project_dir: &Path,
    server: &str,
    scope: McpScope,
    run: impl FnOnce(&mut Command) -> std::io::Result<ExitStatus>,
) -> Result<(), String> {
    if scope == McpScope::Project {
        return mcp_project_file::remove(project_dir, server).map(drop);
    }
    let mut cmd = remove_command(scope, project_dir, server)?;
    let status = run(&mut cmd);
    command_result(&cmd, "remove", status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_claude_and_codex_have_commands_and_options_are_refused() {
        assert!(login_command(McpScope::Gemini, "x").unwrap_err().contains("no MCP login"));
        assert!(login_command(McpScope::Claude, "-rf").unwrap_err().contains("starting with `-`"));
        let login = login_command(McpScope::Codex, "luna").unwrap();
        let args: Vec<_> = login.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["mcp", "login", "luna"]);
        assert!(remove_command(McpScope::Orchestrate, Path::new("/"), "jev").unwrap_err().contains("built in"));
        assert!(remove_command(McpScope::Gemini, Path::new("/"), "g").unwrap_err().contains("gemini"));
        let rm = remove_command(McpScope::Claude, Path::new("/tmp"), "luna").unwrap();
        assert_eq!(rm.get_current_dir(), Some(Path::new("/tmp")));
    }

    #[test]
    fn a_project_server_is_removed_from_the_file_without_a_command() {
        let dir = std::env::temp_dir().join(format!("jev-mcp-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let spec = mcp_project_file::McpSpec::parse("npx x", vec![]).unwrap();
        mcp_project_file::add(&dir, "x", &spec).unwrap();
        remove(&dir, "x", McpScope::Project, |_| panic!("no command for the project file")).unwrap();
        assert!(remove(&dir, "x", McpScope::Project, |_| panic!()).is_err());
        let failed = remove(&dir, "x", McpScope::Claude, |_| Err(std::io::Error::other("nope")));
        assert!(failed.unwrap_err().contains("failed to run"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
