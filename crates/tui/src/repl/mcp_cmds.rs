//! `/mcp`: the MCP servers the providers are configured with. Interactive by default (the
//! list of [`crate::views::mcp_picker`]), the plain table with `/mcp list` or without
//! a terminal, and `/mcp login <server>` to sign in with the provider's own CLI.

use std::io::IsTerminal;
use std::path::Path;

use jev_backend::infrastructure::mcp_discovery::{self, McpRow, McpScope};
use jev_backend::infrastructure::mcp_project_file::{self, McpSpec};
use jev_backend::infrastructure::{mcp_health_check, mcp_server};
use crate::views::mcp_add_form::McpAddForm;
use jev_shared::infrastructure::env_file as envfile;
use crate::command::McpCmd;
use crate::render as uifmt;
use crate::render::look::Look;
use crate::repl::session::Repl;
use crate::tty::terminal_guard as terminal;

impl Repl {
    /// `/mcp [list | login [<server>]]`.
    pub(super) fn mcp(&mut self, cmd: McpCmd) {
        let interactive = self.paging && std::io::stdin().is_terminal();
        match cmd {
            McpCmd::Browse if interactive => self.mcp_browse(),
            McpCmd::Browse | McpCmd::List => {
                let rows = self.mcp_rows();
                self.page_out(&uifmt::mcp_text(&rows, self.out_style(), self.console.width()));
            }
            McpCmd::Login(server) => self.mcp_login(&server),
            McpCmd::Add(Some((name, target))) => match McpSpec::parse(&target, Vec::new()) {
                Some(spec) => self.mcp_add(&name, &spec),
                None => self.say_dim("usage: /mcp add <name> <url | command…>"),
            },
            McpCmd::Add(None) => self.mcp_add_form(),
        }
    }

    /// `/mcp add` with nothing after it: the form on the full screen; elsewhere, how to add
    /// one in a line.
    fn mcp_add_form(&mut self) {
        if !self.console.full_screen() {
            return self.say_dim("usage: /mcp add <name> <url | command…>   (saved to this project's .mcp.json)");
        }
        let taken = mcp_server::group(&self.mcp_rows()).into_iter().map(|s| s.name).collect();
        match self.console.view(McpAddForm::new(taken)) {
            Some(Some(add)) => self.mcp_add(&add.name, &add.spec),
            _ => self.say_dim("No server added."),
        }
    }

    /// Save a server to the project's `.mcp.json` and say so.
    fn mcp_add(&mut self, name: &str, spec: &McpSpec) {
        let lk = Look::new(self.out_style());
        match mcp_project_file::add(self.engine.dir(), name, spec) {
            Ok(path) => {
                mcp_health_check::forget_checks();
                let shown = path.strip_prefix(self.engine.dir()).unwrap_or(&path).display().to_string();
                self.console.out(&format!("{} {} {}", lk.added("✓"), lk.ink(&format!("added {}", crate::render::clean(name))), lk.faint(&format!("· {} · saved to {shown} · /mcp checks it", spec.about()))));
            }
            Err(e) => self.console.out(&format!("{} {}", lk.alert("✗"), lk.secondary(&format!("not added: {e}")))),
        }
    }

    fn mcp_rows(&self) -> Vec<McpRow> {
        mcp_discovery::discover(self.engine.dir(), self.home.as_deref().map(Path::new), self.engine.orchestrate())
    }

    /// The list, its status dots filled in by checks running while it is open; a login
    /// chosen on a server's card runs once the list is closed.
    fn mcp_browse(&mut self) {
        let style = self.out_style();
        let servers = mcp_server::group(&self.mcp_rows());
        if servers.is_empty() {
            return self.page_out(&uifmt::mcp_text(&[], style, self.console.width()));
        }
        let answers = mcp_health_check::check_in_background(&servers);
        let chosen = self.console.with_terminal(|| crate::views::mcp_picker::session::run(servers, answers, style, terminal::rows(), terminal::width()));
        if let Some((server, scope)) = chosen {
            self.mcp_login_with(&server, scope);
        }
    }

    /// `/mcp login <server>`: with the first provider that can sign in to it.
    fn mcp_login(&mut self, server: &str) {
        let lk = Look::new(self.out_style());
        let servers = mcp_server::group(&self.mcp_rows());
        let Some(found) = servers.iter().find(|s| s.name == server) else {
            let names: Vec<&str> = servers.iter().map(|s| s.name.as_str()).collect();
            let known = if names.is_empty() { String::new() } else { format!(" Configured: {}.", names.join(", ")) };
            self.console.out(&format!("{} {}", lk.alert("✗"), lk.secondary(&format!("Server `{server}` is not configured in any provider.{known}"))));
            return;
        };
        let Some(&scope) = found.login_scopes().first() else {
            let scopes: Vec<String> = found.presences.iter().map(|p| p.scope.to_string()).collect();
            let why = format!("`{server}` ({}, under {}) has no login: only HTTP servers configured for claude or codex do.", found.transport, scopes.join(", "));
            self.console.out(&format!("  {}", lk.faint(&why)));
            return;
        };
        self.mcp_login_with(server, scope);
    }

    /// Run `<provider> mcp login <server>` in the terminal.
    fn mcp_login_with(&mut self, server: &str, scope: McpScope) {
        let lk = Look::new(self.out_style());
        let bin = match scope {
            McpScope::Claude => envfile::lookup("CLAUDE_BIN").unwrap_or_else(|| "claude".into()),
            McpScope::Codex => envfile::lookup("CODEX_BIN").unwrap_or_else(|| "codex".into()),
            other => {
                self.console.out(&format!("  {}", lk.faint(&format!("{other} has no MCP login command."))));
                return;
            }
        };
        self.console.out(&format!("{} {}", lk.faint("→ log in"), lk.secondary(&format!("`{}` via `{bin} mcp login`…", crate::render::clean(server)))));
        let status = self.console.with_terminal(|| std::process::Command::new(&bin).args(["mcp", "login", server]).status());
        // Whatever happened, the kept health answers may be wrong now.
        mcp_health_check::forget_checks();
        match status {
            Ok(s) if s.success() => self.console.out(&format!("{} {}", lk.added("✓"), lk.ink(&format!("Signed in to `{}`.", crate::render::clean(server))))),
            Ok(s) => self.console.out(&format!("{} {}", lk.alert("✗"), lk.secondary(&format!("Login failed with exit code: {:?}", s.code())))),
            Err(e) => self.console.out(&format!("{} {}", lk.alert("✗"), lk.secondary(&format!("Failed to run `{bin}`: {e}")))),
        }
    }
}
