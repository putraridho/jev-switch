// A turn's tool calls as the calm step rows of the jev-code terminal: read-only work (files
// read, searches, commands that only look) is grouped into one row, every command that
// changes or tests something gets its own row with its real exit status, every edit its own
// row with its line counts, and hand-offs to workers one row each. Pure functions of the
// tool list.

import type { ChatToolCall } from "../ipc/chat-bindings/ChatToolCall";

/** Where a step stands: finished well, failed, still running, or not reported. */
export type StepState = "done" | "failed" | "running" | "plain";

/** One read-only call inside a grouped row. */
export type ReadKind = "file" | "search" | "command";

/** One row of a turn's steps. */
export type StepRow =
  | {
      kind: "read";
      files: number;
      searches: number;
      commands: number;
      state: StepState;
      /** Commands that failed, for "✗ 1 failed". */
      failed: number;
      tools: readonly ChatToolCall[];
    }
  | {
      kind: "edit";
      path: string;
      added: number;
      removed: number;
      state: StepState;
      tool: ChatToolCall;
    }
  | {
      kind: "command";
      command: string;
      state: StepState;
      /** The exit code when the output says it (or 0 for a success). */
      exit: number | null;
      tool: ChatToolCall;
    }
  | {
      kind: "handoff";
      brief: string;
      state: StepState;
      tool: ChatToolCall;
    }
  | {
      kind: "other";
      verb: string;
      detail: string;
      state: StepState;
      tool: ChatToolCall;
    };

const FILE_TOOLS = new Set([
  "read",
  "read_file",
  "view",
  "notebookread",
  "read_many_files",
]);
const SEARCH_TOOLS = new Set([
  "grep",
  "glob",
  "ls",
  "list_directory",
  "search",
  "search_files",
  "find_files",
  "websearch",
  "webfetch",
  "web_search",
  "web_fetch",
  "toolsearch",
]);
const SHELL_TOOLS = new Set([
  "bash",
  "shell",
  "exec_command",
  "run_shell_command",
  "local_shell",
]);
const EDIT_TOOLS = new Set([
  "edit",
  "multiedit",
  "write",
  "apply_patch",
  "write_file",
  "replace",
  "edit_file",
  "notebookedit",
  "str_replace_editor",
]);
const HANDOFF = /delegate|spawn_worker|^task$|^agent$/i;

/** Programs that only look: a command made only of these (and no redirect) is read-only. */
const LOOKING = new Set([
  "ls",
  "cat",
  "head",
  "tail",
  "rg",
  "grep",
  "find",
  "fd",
  "pwd",
  "wc",
  "tree",
  "stat",
  "file",
  "which",
  "echo",
  "jq",
  "du",
  "less",
  "sort",
  "uniq",
  "cut",
  "realpath",
  "basename",
  "dirname",
  "cd",
  "true",
]);
const LOOKING_GIT = new Set([
  "status",
  "log",
  "diff",
  "show",
  "branch",
  "rev-parse",
  "ls-files",
  "blame",
  "grep",
  "remote",
]);

/** Splits "Bash pnpm test" into the tool name and the rest. */
export function splitSummary(summary: string): { name: string; arg: string } {
  const trimmed = summary.trim();
  const space = trimmed.indexOf(" ");
  if (space < 0) return { name: trimmed, arg: "" };
  return {
    name: trimmed.slice(0, space),
    arg: trimmed.slice(space + 1).trim(),
  };
}

/** The tool's short name: an MCP tool's last part ("mcp__jev__delegate" → "delegate"). */
function shortName(name: string): string {
  const parts = name.split("__");
  return (parts.at(-1) ?? name).toLowerCase();
}

/** Whether a shell command only looks (reads, lists, searches) and changes nothing. */
export function isLookingCommand(command: string): boolean {
  const text = command.trim();
  if (text === "") return false;
  // A redirect into a file writes; into /dev/null or another descriptor it does not.
  const withoutHarmless = text
    .replace(/\d?>&\d/g, "")
    .replace(/\d?>\s*\/dev\/null/g, "");
  if (withoutHarmless.includes(">")) return false;
  const segments = withoutHarmless
    .split(/&&|\|\||;|\|/)
    .map((s) => s.trim())
    .filter(Boolean);
  if (segments.length === 0) return false;
  return segments.every((segment) => {
    const words = segment.split(/\s+/);
    const program = (words[0] ?? "").replace(/^.*\//, "");
    if (program === "git") return LOOKING_GIT.has(words[1] ?? "");
    if (program === "sed") return !words.some((w) => w.startsWith("-i"));
    return LOOKING.has(program);
  });
}

/** What a call is, for grouping. */
export function classify(
  tool: ChatToolCall,
):
  | { kind: "read"; read: ReadKind }
  | { kind: Exclude<StepRow["kind"], "read"> } {
  const parts = splitSummary(tool.summary);
  const short = shortName(parts.name);
  const arg = parts.arg;
  if (tool.edit !== null || EDIT_TOOLS.has(short)) return { kind: "edit" };
  if (FILE_TOOLS.has(short)) return { kind: "read", read: "file" };
  if (SEARCH_TOOLS.has(short)) return { kind: "read", read: "search" };
  if (SHELL_TOOLS.has(short)) {
    return isLookingCommand(arg)
      ? { kind: "read", read: "command" }
      : { kind: "command" };
  }
  if (HANDOFF.test(short)) return { kind: "handoff" };
  return { kind: "other" };
}

/** A call's state; with no result yet it is running while the turn is live. */
export function stepState(tool: ChatToolCall, live: boolean): StepState {
  if (tool.ok === true) return "done";
  if (tool.ok === false) return "failed";
  return live ? "running" : "plain";
}

/** The exit code a command's output names ("Exit code 2", "exit status: 1"). */
export function exitCode(tool: ChatToolCall): number | null {
  if (tool.ok === true) return 0;
  const hit = /exit(?:\s+(?:code|status))?\s*[:=]?\s*(\d{1,3})\b/i.exec(
    tool.output_preview ?? "",
  );
  return hit ? Number(hit[1]) : null;
}

/** The worst of several states: failed, then running, then done; plain only when all are. */
function combine(states: readonly StepState[]): StepState {
  if (states.includes("failed")) return "failed";
  if (states.includes("running")) return "running";
  if (states.includes("done")) return "done";
  return "plain";
}

/** Groups a turn's calls into rows (consecutive read-only calls share one row). */
export function groupSteps(
  tools: readonly ChatToolCall[],
  live = false,
): StepRow[] {
  const rows: StepRow[] = [];
  let reads: { tool: ChatToolCall; read: ReadKind }[] = [];
  const flush = (): void => {
    if (reads.length === 0) return;
    const commands = reads.filter((r) => r.read === "command");
    const states = reads.map((r) => stepState(r.tool, live));
    rows.push({
      kind: "read",
      files: reads.filter((r) => r.read === "file").length,
      searches: reads.filter((r) => r.read === "search").length,
      commands: commands.length,
      failed: commands.filter((r) => r.tool.ok === false).length,
      state: combine(states),
      tools: reads.map((r) => r.tool),
    });
    reads = [];
  };
  for (const tool of tools) {
    const what = classify(tool);
    if (what.kind === "read") {
      reads.push({ tool, read: what.read });
      continue;
    }
    flush();
    const state = stepState(tool, live);
    const parts = splitSummary(tool.summary);
    const name = parts.name;
    const arg = parts.arg;
    switch (what.kind) {
      case "edit":
        rows.push({
          kind: "edit",
          path: tool.edit?.path ?? arg,
          added: tool.edit?.added.length ?? 0,
          removed: tool.edit?.removed.length ?? 0,
          state,
          tool,
        });
        break;
      case "command":
        rows.push({
          kind: "command",
          command: arg,
          state,
          exit: exitCode(tool),
          tool,
        });
        break;
      case "handoff":
        rows.push({ kind: "handoff", brief: arg || name, state, tool });
        break;
      case "other":
        rows.push({
          kind: "other",
          verb: shortVerb(name),
          detail: arg,
          state,
          tool,
        });
        break;
    }
  }
  flush();
  return rows;
}

/** "mcp__github__get_pr" → "Get pr"; "WebFetch" stays. */
function shortVerb(name: string): string {
  const short = name.split("__").at(-1) ?? name;
  const words = short.replaceAll("_", " ").trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

function plural(n: number, one: string, many: string): string {
  return `${String(n)} ${n === 1 ? one : many}`;
}

/**
 * The verb and details of a grouped read row: "Read" + ["9 files", "searched 1",
 * "ran 1 command"]. With no files the first kind present takes the verb.
 */
export function readLine(
  row: Extract<StepRow, { kind: "read" }>,
  narrow = false,
): { verb: string; details: string[] } {
  const ran = (n: number): string =>
    narrow ? `ran ${String(n)}` : `ran ${plural(n, "command", "commands")}`;
  if (row.files > 0) {
    const details = [plural(row.files, "file", "files")];
    if (row.searches > 0) details.push(`searched ${String(row.searches)}`);
    if (row.commands > 0) details.push(ran(row.commands));
    return { verb: "Read", details };
  }
  if (row.searches > 0) {
    const details = [plural(row.searches, "search", "searches")];
    if (row.commands > 0) details.push(ran(row.commands));
    return { verb: "Searched", details };
  }
  return {
    verb: "Ran",
    details: [plural(row.commands, "command", "commands")],
  };
}

/** The status at the end of a grouped read row: "✓ all exit 0", "✗ 1 failed", "reading 1". */
export function readStatus(row: Extract<StepRow, { kind: "read" }>): string {
  if (row.state === "failed")
    return row.failed > 0 ? `${String(row.failed)} failed` : "failed";
  if (row.state === "running") {
    const running = row.tools.filter((t) => t.ok === null).length;
    return `reading ${String(running)}`;
  }
  if (row.state === "done") {
    if (row.commands > 1) return "all exit 0";
    if (row.commands === 1) return "exit 0";
    return "";
  }
  return "";
}

/** A command row's status: "exit 0", "exit 2", "failed", "running", or nothing. */
export function commandStatus(
  row: Extract<StepRow, { kind: "command" }>,
): string {
  if (row.state === "running") return "running";
  if (row.exit !== null) return `exit ${String(row.exit)}`;
  if (row.state === "failed") return "failed";
  return "";
}

/** A step in a few words, for a label on the 3D path: "Read 9 files", "auth.rs +9 −2",
 * "cargo test", a hand-off's brief. */
export function stepLabel(row: StepRow): string {
  switch (row.kind) {
    case "read": {
      const line = readLine(row, true);
      return `${line.verb} ${line.details[0] ?? ""}`.trim();
    }
    case "edit": {
      const name = row.path.split("/").at(-1) ?? row.path;
      return `${name} +${String(row.added)} −${String(row.removed)}`;
    }
    case "command":
      return row.command;
    case "handoff":
      return row.brief;
    case "other":
      return `${row.verb} ${row.detail}`.trim();
  }
}

/** Counts for the rail's "This turn" block: "read 9 · ran 3 · search 1". */
export function stepCounts(rows: readonly StepRow[]): string {
  let read = 0;
  let ran = 0;
  let search = 0;
  let edited = 0;
  for (const row of rows) {
    if (row.kind === "read") {
      read += row.files;
      search += row.searches;
      ran += row.commands;
    } else if (row.kind === "command") ran += 1;
    else if (row.kind === "edit") edited += 1;
  }
  const parts: string[] = [];
  if (read > 0) parts.push(`read ${String(read)}`);
  if (edited > 0) parts.push(`edited ${String(edited)}`);
  if (ran > 0) parts.push(`ran ${String(ran)}`);
  if (search > 0) parts.push(`search ${String(search)}`);
  return parts.join(" · ");
}
