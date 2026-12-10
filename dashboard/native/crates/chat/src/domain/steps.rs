//! A turn's tool calls as the conversation's step rows. Between two commands, the read-only
//! work (files read, searches, commands that only look) is one "Read" row; every edit is a
//! row with its line counts (consecutive edits to one file are one row); every command that
//! changes or tests something is a shell row with its own exit status. A provider keeping
//! its own task list is not a step. Pure: the adapter hands in plain [`ToolCall`]s.

use std::time::Duration;

use super::transcript::{Command, CommandState, Reading, Step, Text};

/// The diff an edit tool call made, as counts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EditDiff {
    /// The file.
    pub path: Text,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
}

/// One tool call as the provider reported it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolCall {
    /// "Bash cargo test": the tool's name, then what it was given.
    pub summary: Text,
    /// Whether it worked; `None` while it runs or when no result was reported.
    pub ok: Option<bool>,
    /// The start of its output, empty when none.
    pub output: Text,
    /// The change it made, for an edit.
    pub edit: Option<EditDiff>,
}

/// Where the turn that made the calls stands, which decides what a call with no result
/// means.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ending {
    /// The turn still runs: the call is going.
    Live,
    /// The turn answered: a call that never reported passed.
    Answered,
    /// You stopped the turn: a call that never reported was cut short (exit 130, as a
    /// terminal shows an interrupted command).
    Stopped,
    /// The provider failed: a call that never reported did not pass.
    Failed,
}

/// What a call is, for grouping.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    /// A file read.
    File,
    /// A search, a listing or a web lookup.
    Search,
    /// A shell command that only looks.
    Look,
    /// A shell command that changes or tests something.
    Shell,
    /// A file edit.
    Edit,
    /// Anything else; not shown as a step.
    Other,
}

const FILE_TOOLS: [&str; 9] = ["read", "view_file", "view_file_outline", "view_code_item", "read_url_content", "read_file", "view", "notebookread", "read_many_files"];
const SEARCH_TOOLS: [&str; 18] = [
    "grep", "glob", "ls", "list_directory", "search", "search_files", "find_files", "websearch", "webfetch", "web_search", "web_fetch", "toolsearch", "list_dir",
    "find_by_name", "grep_search", "codebase_search", "search_web", "command_status",
];
const SHELL_TOOLS: [&str; 6] = ["bash", "shell", "exec_command", "run_shell_command", "local_shell", "run_command"];
const EDIT_TOOLS: [&str; 12] = [
    "edit", "multiedit", "write", "apply_patch", "write_file", "replace", "edit_file", "notebookedit", "str_replace_editor", "replace_file_content",
    "multi_replace_file_content", "write_to_file",
];
/// Programs that only look.
const LOOKING: [&str; 29] = [
    "ls", "cat", "head", "tail", "rg", "grep", "find", "fd", "pwd", "wc", "tree", "stat", "file", "which", "echo", "jq", "du", "less", "sort", "uniq", "cut", "realpath",
    "basename", "dirname", "cd", "true", "env", "printenv", "diff",
];
/// The git subcommands that only look.
const LOOKING_GIT: [&str; 10] = ["status", "log", "diff", "show", "branch", "rev-parse", "ls-files", "blame", "grep", "remote"];

/// Splits "Bash pnpm test" into the tool's name and the rest.
fn split(summary: &str) -> (&str, &str) {
    let summary = summary.trim();
    match summary.split_once(' ') {
        Some((name, arg)) => (name, arg.trim()),
        None => (summary, ""),
    }
}

/// The tool's short name, lower case: an MCP tool's last part ("mcp__jev__delegate" is
/// "delegate").
fn short_name(name: &str) -> String {
    name.rsplit("__").next().unwrap_or(name).to_ascii_lowercase()
}

/// `command` with each quoted part emptied, so a quoted `|` or `>` is not taken for syntax.
fn unquoted(command: &str) -> String {
    let mut out = String::with_capacity(command.len());
    let mut quote: Option<char> = None;
    for c in command.chars() {
        match (quote, c) {
            (None, '\'' | '"') => {
                quote = Some(c);
                out.push(c);
            }
            (Some(q), c) if c == q => {
                quote = None;
                out.push(c);
            }
            (Some(_), _) => {}
            (None, c) => out.push(c),
        }
    }
    out
}

/// Whether a shell command only looks (reads, lists, searches) and changes nothing.
pub fn is_looking(command: &str) -> bool {
    let text = unquoted(command.trim());
    if text.is_empty() {
        return false;
    }
    // A redirect into a file writes; into /dev/null or another descriptor it does not.
    let text = text.replace("2>&1", "").replace("1>&2", "").replace("2>/dev/null", "").replace("2> /dev/null", "").replace(">/dev/null", "").replace("> /dev/null", "");
    if text.contains('>') {
        return false;
    }
    let text = text.replace("&&", ";").replace("||", ";").replace('|', ";");
    let mut segments = text.split(';').map(str::trim).filter(|s| !s.is_empty()).peekable();
    if segments.peek().is_none() {
        return false;
    }
    segments.all(|segment| {
        let mut words = segment.split_whitespace();
        let program = words.next().unwrap_or("").rsplit('/').next().unwrap_or("");
        match program {
            "git" => words.next().is_some_and(|sub| LOOKING_GIT.contains(&sub)),
            "sed" => !words.any(|w| w.starts_with("-i")),
            program => LOOKING.contains(&program),
        }
    })
}

fn kind(call: &ToolCall) -> Kind {
    let (name, arg) = split(&call.summary);
    let short = short_name(name);
    let short = short.as_str();
    if call.edit.is_some() || EDIT_TOOLS.contains(&short) {
        Kind::Edit
    } else if FILE_TOOLS.contains(&short) {
        Kind::File
    } else if SEARCH_TOOLS.contains(&short) {
        Kind::Search
    } else if SHELL_TOOLS.contains(&short) {
        if is_looking(arg) {
            Kind::Look
        } else {
            Kind::Shell
        }
    } else {
        Kind::Other
    }
}

/// The exit code a failed command's output names ("Exit code 2", "exit status: 1"), else 1.
pub fn exit_code(output: &str) -> i32 {
    let lower = output.to_ascii_lowercase();
    let Some(at) = lower.find("exit") else {
        return 1;
    };
    let rest = &lower[at + 4..];
    let rest = rest.trim_start_matches(|c: char| c.is_whitespace());
    let rest = rest.strip_prefix("code").or_else(|| rest.strip_prefix("status")).unwrap_or(rest);
    let digits: String = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ':' || c == '=').chars().take_while(char::is_ascii_digit).take(3).collect();
    digits.parse().ok().filter(|code| *code != 0).unwrap_or(1)
}

/// The shell row for `call`.
fn command(call: &ToolCall, ending: Ending) -> Step {
    let (_, line) = split(&call.summary);
    let state = match call.ok {
        Some(true) => CommandState::Exited { code: 0, took: Duration::ZERO },
        Some(false) => CommandState::Exited { code: exit_code(&call.output), took: Duration::ZERO },
        None => match ending {
            Ending::Live => CommandState::Running,
            Ending::Answered => CommandState::Exited { code: 0, took: Duration::ZERO },
            Ending::Stopped => CommandState::Exited { code: 130, took: Duration::ZERO },
            Ending::Failed => CommandState::Exited { code: 1, took: Duration::ZERO },
        },
    };
    Step::Run(Command { line: line.into(), state })
}

/// The edit row for `call`: its diff's path, else the path its summary names.
fn edit(call: &ToolCall) -> Step {
    let (path, added, removed) = match &call.edit {
        Some(diff) => (diff.path.clone(), diff.added, diff.removed),
        None => (split(&call.summary).1.into(), 0, 0),
    };
    Step::Edit { path, added, removed }
}

/// The rows of a turn's `calls`, in the order they happened. `ending` says what a call
/// without a result means.
pub fn steps(calls: &[ToolCall], ending: Ending) -> Vec<Step> {
    let mut rows: Vec<Step> = Vec::new();
    for call in calls {
        let running = call.ok.is_none() && ending == Ending::Live;
        match kind(call) {
            Kind::Other => {}
            Kind::Shell => rows.push(command(call, ending)),
            Kind::Edit => match (edit(call), rows.last_mut()) {
                (Step::Edit { path, added, removed }, Some(Step::Edit { path: last, added: a, removed: r })) if *last == path => {
                    *a += added;
                    *r += removed;
                }
                (row, _) => rows.push(row),
            },
            read @ (Kind::File | Kind::Search | Kind::Look) => {
                if !matches!(rows.last(), Some(Step::Read(_))) {
                    rows.push(Step::Read(Reading::default()));
                }
                if let Some(Step::Read(reading)) = rows.last_mut() {
                    match read {
                        Kind::File => reading.files += 1,
                        Kind::Search => reading.searches += 1,
                        _ => reading.commands += 1,
                    }
                    if running {
                        reading.reading += 1;
                    }
                    if call.ok == Some(false) && read == Kind::Look {
                        reading.failed += 1;
                    }
                }
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(summary: &str, ok: Option<bool>) -> ToolCall {
        ToolCall { summary: summary.into(), ok, output: "".into(), edit: None }
    }

    #[test]
    fn reads_and_looking_commands_make_one_row() {
        let rows = steps(&[call("Read src/a.rs", Some(true)), call("Grep foo", Some(true)), call("Bash ls -la", Some(true)), call("Read b.rs", None)], Ending::Live);
        assert_eq!(rows, vec![Step::Read(Reading { files: 2, searches: 1, commands: 1, reading: 1, failed: 0 })]);
    }

    #[test]
    fn a_command_that_changes_something_is_its_own_row_with_its_exit_status() {
        let mut failed = call("Bash cargo test", Some(false));
        failed.output = "error: Exit code 101".into();
        let rows = steps(&[call("Read a.rs", Some(true)), failed, call("Bash pnpm build", None), call("Read c.rs", Some(true))], Ending::Live);
        assert_eq!(rows.len(), 4);
        assert!(matches!(&rows[1], Step::Run(Command { line, state: CommandState::Exited { code: 101, .. } }) if &**line == "cargo test"));
        assert!(matches!(&rows[2], Step::Run(Command { state: CommandState::Running, .. })));
        // A finished turn leaves no command running.
        let done = steps(&[call("Bash pnpm build", None)], Ending::Answered);
        assert!(matches!(&done[0], Step::Run(Command { state: CommandState::Exited { code: 0, .. }, .. })));
        // A stopped or failed turn does not pass what never reported.
        assert!(matches!(&steps(&[call("Bash sleep 300", None)], Ending::Stopped)[0], Step::Run(Command { state: CommandState::Exited { code: 130, .. }, .. })));
        assert!(matches!(&steps(&[call("Bash x", None)], Ending::Failed)[0], Step::Run(Command { state: CommandState::Exited { code: 1, .. }, .. })));
    }

    #[test]
    fn edits_to_one_file_in_a_row_are_one_row() {
        let diff = |path: &str, added, removed| ToolCall {
            summary: format!("Edit {path}").into(),
            ok: Some(true),
            output: "".into(),
            edit: Some(EditDiff { path: path.into(), added, removed }),
        };
        let rows = steps(&[diff("a.rs", 3, 1), diff("a.rs", 2, 0), diff("b.rs", 1, 1)], Ending::Answered);
        assert_eq!(
            rows,
            vec![Step::Edit { path: "a.rs".into(), added: 5, removed: 1 }, Step::Edit { path: "b.rs".into(), added: 1, removed: 1 }]
        );
        // A provider that names the edit by its title alone still shows a row.
        assert_eq!(steps(&[call("Write notes.md", Some(true))], Ending::Answered), vec![Step::Edit { path: "notes.md".into(), added: 0, removed: 0 }]);
    }

    #[test]
    fn a_providers_own_task_list_and_unknown_tools_are_not_steps() {
        assert!(steps(&[call("TodoWrite", Some(true)), call("mcp__linear__create_issue x", Some(true))], Ending::Answered).is_empty());
    }

    #[test]
    fn only_a_command_made_of_looking_programs_is_read_only() {
        assert!(is_looking("ls -la src && cat a.txt | head -5"));
        assert!(is_looking("git status"));
        assert!(!is_looking("cargo test 2>&1 | tail -3"));
        assert!(!is_looking("echo hi > out.txt"));
        assert!(is_looking("echo \"a > b\""));
        assert!(!is_looking("git commit -m x"));
        assert!(!is_looking("sed -i s/a/b/ f"));
        assert!(is_looking("ls 2>/dev/null"));
        assert!(!is_looking(""));
    }

    #[test]
    fn the_exit_code_is_read_from_the_output() {
        assert_eq!(exit_code("Exit code 2"), 2);
        assert_eq!(exit_code("process exit status: 127"), 127);
        assert_eq!(exit_code("boom"), 1);
        assert_eq!(exit_code("exit code 0"), 1);
    }
}
