// A turn's tool calls as the calm step rows of the jev-code terminal (fb-design v1
// CHANGES-chat "Calm turn style"). Between two commands, the read-only work (files read,
// searches, commands that only look) is one row and the edits are one row ("Edited 12
// files +140 −22", which opens to a row per file); every command that changes or tests
// something gets its own row with its real exit status, shown once however often it ran;
// hand-offs to workers one row each. Task-list bookkeeping (a provider updating its own
// plan) is not a step: it is counted on one quiet row at the end. Pure functions of the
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
      /** Calls still running (see `groupSteps`); counted from `tools` when absent. */
      running?: number;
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
      kind: "edits";
      /** One entry per file, in the order first edited. */
      files: readonly EditedFile[];
      added: number;
      removed: number;
      state: StepState;
      tools: readonly ChatToolCall[];
    }
  | {
      kind: "command";
      command: string;
      state: StepState;
      /** The exit code when the output says it (or 0 for a success). */
      exit: number | null;
      tool: ChatToolCall;
      /** How often the turn ran this same command; the row shows the latest run. */
      runs?: number;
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
    }
  | {
      kind: "bookkeeping";
      /** How often the provider updated its own task list or plan. */
      updates: number;
      /** Always quiet: bookkeeping has no status of its own. */
      state: "plain";
      tools: readonly ChatToolCall[];
    };

/** One file inside an "Edited N files" row; `path` is null when the provider named none. */
export type EditedFile = {
  path: string | null;
  added: number;
  removed: number;
  state: StepState;
  tools: readonly ChatToolCall[];
};

const FILE_TOOLS = new Set([
  "read",
  "view_file",
  "view_file_outline",
  "view_code_item",
  "read_url_content",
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
  "list_dir",
  "find_by_name",
  "grep_search",
  "codebase_search",
  "search_web",
  "command_status",
]);
const SHELL_TOOLS = new Set([
  "bash",
  "shell",
  "exec_command",
  "run_shell_command",
  "local_shell",
  "run_command",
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
  "replace_file_content",
  "multi_replace_file_content",
  "write_to_file",
]);
/** A provider keeping its own task list or plan: bookkeeping, not work on the code. */
const BOOKKEEPING = new Set([
  "todowrite",
  "todoread",
  "todo_write",
  "todo_read",
  "write_todos",
  "update_todos",
  "update_plan",
  "update_steps",
  "manage_task",
  "task_boundary",
  "exitplanmode",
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
  "env",
  "printenv",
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
  // Quoted text is an argument, never a pipe, a separator or a redirect.
  const text = command
    .trim()
    .replace(/'[^']*'/g, "''")
    .replace(/"(?:[^"\\]|\\.)*"/g, '""');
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
  | { kind: Exclude<StepRow["kind"], "read" | "edits"> } {
  const parts = splitSummary(tool.summary);
  const short = shortName(parts.name);
  const arg = parts.arg;
  if (tool.edit !== null || EDIT_TOOLS.has(short)) return { kind: "edit" };
  if (BOOKKEEPING.has(short)) return { kind: "bookkeeping" };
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

/** The path a file read names ("view_file /a/b.ts" → "/a/b.ts"), else the whole summary. */
export function readTarget(tool: ChatToolCall): string {
  const parts = splitSummary(tool.summary);
  return parts.arg === "" ? parts.name : parts.arg;
}

/** The file an edit touches: its diff's path, else the path its summary names, else null
 * (some providers announce an edit by its title alone, "Edit"). */
export function editPath(tool: ChatToolCall): string | null {
  if (tool.edit?.path) return tool.edit.path;
  const arg = splitSummary(tool.summary).arg;
  return arg === "" ? null : arg;
}

/** Folds a run of edits into one entry per file (edits the provider named no file for stay
 * one entry each: they may be different files). */
export function editedFiles(
  edits: readonly { tool: ChatToolCall; state: StepState }[],
): EditedFile[] {
  const files: EditedFile[] = [];
  const byPath = new Map<string, EditedFile>();
  for (const entry of edits) {
    const tool = entry.tool;
    const state = entry.state;
    const path = editPath(tool);
    const added = tool.edit?.added.length ?? 0;
    const removed = tool.edit?.removed.length ?? 0;
    const known = path === null ? undefined : byPath.get(path);
    if (known === undefined) {
      const file: EditedFile = { path, added, removed, state, tools: [tool] };
      files.push(file);
      if (path !== null) byPath.set(path, file);
      continue;
    }
    const merged: EditedFile = {
      path,
      added: known.added + added,
      removed: known.removed + removed,
      state: combine([known.state, state]),
      tools: [...known.tools, tool],
    };
    files[files.indexOf(known)] = merged;
    byPath.set(path ?? "", merged);
  }
  return files;
}

/**
 * Each call's state. In a live turn a call with no result is running only while it can
 * still be: a command (it may run in the background) or the newest call. Any other call
 * the provider has moved on from is settled, even when the provider never reported its
 * result.
 */
export function callStates(
  tools: readonly ChatToolCall[],
  live: boolean,
): StepState[] {
  const last = tools.length - 1;
  return tools.map((tool, i) => {
    const state = stepState(tool, live);
    if (state !== "running") return state;
    return classify(tool).kind === "command" || i === last
      ? "running"
      : "plain";
  });
}

/**
 * Groups a turn's calls into rows. Between two commands (or hand-offs, or other tools) the
 * read-only calls share one row and the edits share one row, in the order each kind first
 * appeared; a single edit keeps its own "Edit <path>" row. A command the turn ran more than
 * once shows once, where it last ran, with its latest status. Bookkeeping is counted on one
 * row at the end. States follow `callStates`.
 */
export function groupSteps(
  tools: readonly ChatToolCall[],
  live = false,
): StepRow[] {
  const kinds = tools.map(classify);
  const commandOf = (i: number): string | null =>
    kinds[i]?.kind === "command"
      ? splitSummary(tools[i]?.summary ?? "").arg
      : null;
  // The last run of each command, and how often it ran.
  const lastRun = new Map<string, number>();
  const runs = new Map<string, number>();
  tools.forEach((_, i) => {
    const command = commandOf(i);
    if (command === null) return;
    lastRun.set(command, i);
    runs.set(command, (runs.get(command) ?? 0) + 1);
  });
  const states = callStates(tools, live);
  const stateAt = (i: number): StepState => states[i] ?? "plain";

  const rows: StepRow[] = [];
  const bookkeeping: ChatToolCall[] = [];
  let reads: { tool: ChatToolCall; read: ReadKind; state: StepState }[] = [];
  let edits: { tool: ChatToolCall; state: StepState }[] = [];
  let order: ("read" | "edit")[] = [];
  const readRow = (): StepRow => {
    const commands = reads.filter((r) => r.read === "command");
    const states = reads.map((r) => r.state);
    return {
      kind: "read",
      files: reads.filter((r) => r.read === "file").length,
      searches: reads.filter((r) => r.read === "search").length,
      commands: commands.length,
      failed: commands.filter((r) => r.tool.ok === false).length,
      state: combine(states),
      tools: reads.map((r) => r.tool),
      running: states.filter((s) => s === "running").length,
    };
  };
  const editRow = (): StepRow => {
    const files = editedFiles(edits);
    const state = combine(edits.map((e) => e.state));
    const added = files.reduce((n, f) => n + f.added, 0);
    const removed = files.reduce((n, f) => n + f.removed, 0);
    const only = edits[0];
    if (edits.length === 1 && only !== undefined)
      return {
        kind: "edit",
        path: editPath(only.tool) ?? "",
        added,
        removed,
        state,
        tool: only.tool,
      };
    return {
      kind: "edits",
      files,
      added,
      removed,
      state,
      tools: edits.map((e) => e.tool),
    };
  };
  const flush = (): void => {
    for (const kind of order)
      rows.push(kind === "read" ? readRow() : editRow());
    reads = [];
    edits = [];
    order = [];
  };

  tools.forEach((tool, i) => {
    const what = kinds[i];
    if (what === undefined) return;
    const state = stateAt(i);
    if (what.kind === "bookkeeping") {
      bookkeeping.push(tool);
      return;
    }
    if (what.kind === "read") {
      if (reads.length === 0) order.push("read");
      reads.push({ tool, read: what.read, state });
      return;
    }
    if (what.kind === "edit") {
      if (edits.length === 0) order.push("edit");
      edits.push({ tool, state });
      return;
    }
    const command = commandOf(i);
    // An earlier run of a command the turn ran again: the later row stands for both.
    if (command !== null && lastRun.get(command) !== i) return;
    flush();
    const parts = splitSummary(tool.summary);
    const name = parts.name;
    const arg = parts.arg;
    switch (what.kind) {
      case "command":
        rows.push({
          kind: "command",
          command: arg,
          state,
          exit: exitCode(tool),
          tool,
          runs: runs.get(arg) ?? 1,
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
  });
  flush();
  if (bookkeeping.length > 0)
    rows.push({
      kind: "bookkeeping",
      updates: bookkeeping.length,
      state: "plain",
      tools: bookkeeping,
    });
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
    const running =
      row.running ?? row.tools.filter((t) => t.ok === null).length;
    return `reading ${String(running)}`;
  }
  if (row.state === "done") {
    if (row.commands > 1) return "all exit 0";
    if (row.commands === 1) return "exit 0";
    return "";
  }
  return "";
}

/** The verb and details of an edits row: "Edited" + "12 files". */
export function editsLine(row: Extract<StepRow, { kind: "edits" }>): {
  verb: string;
  details: string;
} {
  return { verb: "Edited", details: plural(row.files.length, "file", "files") };
}

/** The status of an edits row: "editing", "1 failed", or nothing. */
export function editsStatus(row: Extract<StepRow, { kind: "edits" }>): string {
  if (row.state === "running") return "editing";
  if (row.state === "failed") {
    const failed = row.files.filter((f) => f.state === "failed").length;
    return `${String(failed)} failed`;
  }
  return "";
}

/** The quiet bookkeeping row: "Task list" + "updated 6 times". */
export function bookkeepingLine(
  row: Extract<StepRow, { kind: "bookkeeping" }>,
): {
  verb: string;
  details: string;
} {
  return {
    verb: "Task list",
    details:
      row.updates === 1
        ? "updated once"
        : `updated ${String(row.updates)} times`,
  };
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
      const last = row.path.split("/").at(-1) ?? "";
      const name = last === "" ? "Edit" : last;
      return row.added + row.removed > 0
        ? `${name} +${String(row.added)} −${String(row.removed)}`
        : name;
    }
    case "edits":
      return `Edited ${plural(row.files.length, "file", "files")}`;
    case "bookkeeping":
      return bookkeepingLine(row).verb;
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
    else if (row.kind === "edits") edited += row.files.length;
  }
  const parts: string[] = [];
  if (read > 0) parts.push(`read ${String(read)}`);
  if (edited > 0) parts.push(`edited ${String(edited)}`);
  if (ran > 0) parts.push(`ran ${String(ran)}`);
  if (search > 0) parts.push(`search ${String(search)}`);
  return parts.join(" · ");
}
