// How the workspace lists read on screen (Settings v3, the list + detail pattern): rows
// grouped by scope with the file each group lives in, filter chips with counts, a text
// filter, and the status word of each row. Pure functions of the lists.

import { homeShort } from "../format";
import type { StatusKind } from "../ui/types";
import type {
  McpGroup,
  McpHealth,
  McpList,
  McpScope,
  McpServerView,
  PermissionGroup,
  PermissionList,
  PermissionRuleView,
  SkillList,
  SkillScope,
  SkillView,
} from "./types";

/** One group panel of a list. */
export type ListGroup<Item, Key extends string> = {
  key: Key;
  title: string;
  /** The file (or folder) the group is read from; empty when none. */
  file: string;
  /** One line under the title; empty when none. */
  purpose: string;
  items: Item[];
};

/** One filter chip: its value, word and count. */
export type FilterChip<Value extends string> = {
  value: Value;
  label: string;
  count: number;
};

/** True when every word of `text` is in one of `fields` (case ignored). */
export function matchesText(fields: readonly string[], text: string): boolean {
  const words = text
    .toLowerCase()
    .split(/\s+/)
    .filter((w) => w !== "");
  const hay = fields.join(" ").toLowerCase();
  return words.every((word) => hay.includes(word));
}

function chips<Item, Value extends string>(
  items: readonly Item[],
  defs: readonly [Value, string, (item: Item) => boolean][],
): FilterChip<Value>[] {
  return defs.map(([value, label, test]) => ({
    value,
    label,
    count: items.filter(test).length,
  }));
}

// ---------------------------------------------------------------- MCP servers

/** The provider word for a scope. */
export const scopeName: Record<McpScope, string> = {
  project: "This project",
  claude: "Claude",
  codex: "Codex",
  gemini: "Antigravity",
  orchestrate: "Built in",
};

/** The file a scope is written in. */
export function scopeFile(scope: McpScope, projectFile: string): string {
  switch (scope) {
    case "project":
      return projectFile;
    case "claude":
      return "~/.claude.json";
    case "codex":
      return "~/.codex/config.toml";
    case "gemini":
      return "~/.gemini/settings.json";
    case "orchestrate":
      return "";
  }
}

/** The mark and word of a server's health. */
export function mcpStatus(server: McpServerView): {
  kind: StatusKind;
  word: string;
} {
  const where = server.presences[0]?.scope;
  const owner = where === undefined ? "its provider" : scopeName[where];
  const words: Record<McpHealth, [StatusKind, string]> = {
    checking: ["checking", "Checking…"],
    connected: ["ok", "Connected"],
    needs_login: ["stale", "Needs sign-in"],
    needs_approval: ["stale", "Needs your approval for Claude"],
    failed: [
      "error",
      server.reason === null ? "Failed" : `Failed: ${server.reason}`,
    ],
    disabled: ["off", `Off in ${owner}'s settings`],
    not_checked: [
      "unchecked",
      where === "gemini"
        ? "Not checked: Antigravity doesn't report health"
        : "Not checked yet",
    ],
  };
  const entry: [StatusKind, string] = words[server.health];
  return { kind: entry[0], word: entry[1] };
}

/** The second line of a server row: its tools when connected, else its status. */
export function mcpSummary(server: McpServerView): string {
  if (server.health === "connected" && server.tool_count !== null)
    return `${String(server.tool_count)} tools`;
  return mcpStatus(server).word;
}

/** The providers a server is configured for, in words ("Claude, Codex"). */
export function mcpUsedBy(server: McpServerView): string {
  if (server.group === "built_in") return "Planner";
  const names = server.presences
    .map((p) => scopeName[p.scope])
    .filter((name, at, all) => all.indexOf(name) === at);
  return names.length === 0 ? "Not used yet" : names.join(", ");
}

/** The chip on a global row: which provider it comes from. */
export function mcpSource(server: McpServerView): string | null {
  if (server.origin === "connector") return "claude.ai";
  if (server.origin === "plugin") return "Claude plugin";
  if (server.group !== "global") return null;
  const scope = server.presences[0]?.scope;
  return scope === undefined ? null : scopeName[scope];
}

export type McpFilter = "all" | "connected" | "needs" | "off";

const needsYou = (s: McpServerView): boolean =>
  s.health === "needs_login" ||
  s.health === "needs_approval" ||
  s.health === "failed";

/** All · Connected · Needs you · Off, with counts. */
export function mcpFilters(list: McpList): FilterChip<McpFilter>[] {
  return chips<McpServerView, McpFilter>(list.servers, [
    ["all", "All", () => true],
    ["connected", "Connected", (s) => s.health === "connected"],
    ["needs", "Needs you", needsYou],
    ["off", "Off", offOrQuiet],
  ]);
}

/** The rest (SettingsV3: All 7 = Connected 3 + Needs you 2 + Off 2): turned off, or a
    server its provider does not report on. */
function offOrQuiet(server: McpServerView): boolean {
  return server.health === "disabled" || server.health === "not_checked";
}

function mcpPasses(server: McpServerView, filter: McpFilter): boolean {
  switch (filter) {
    case "all":
      return true;
    case "connected":
      return server.health === "connected";
    case "needs":
      return needsYou(server);
    case "off":
      return offOrQuiet(server);
  }
}

/** This project / From your providers / Built in, filtered; empty groups dropped. */
export function mcpGroups(
  list: McpList,
  filter: McpFilter,
  text: string,
): ListGroup<McpServerView, McpGroup>[] {
  const defs: [McpGroup, string, string, string][] = [
    [
      "project",
      "This project",
      list.project_file,
      "Shared with anyone who opens this folder.",
    ],
    [
      "global",
      "From your providers",
      "",
      "Set up in Claude, Codex or Antigravity; they apply to every project.",
    ],
    ["built_in", "Built in", "", ""],
  ];
  return defs
    .map(([key, title, file, purpose]) => ({
      key,
      title,
      file,
      purpose,
      items: list.servers.filter(
        (s) =>
          s.group === key &&
          mcpPasses(s, filter) &&
          matchesText([s.name, s.target, mcpSource(s) ?? ""], text),
      ),
    }))
    .filter((group) => group.items.length > 0);
}

// ---------------------------------------------------------------- Skills

export type SkillFilter = "all" | "on" | "problems";

/** All · On · Problems, with counts. */
export function skillFilters(list: SkillList): FilterChip<SkillFilter>[] {
  return chips<SkillView, SkillFilter>(list.skills, [
    ["all", "All", () => true],
    ["on", "On", (s) => s.enabled],
    ["problems", "Problems", (s) => s.problem !== null],
  ]);
}

/** A path inside the workspace written from the workspace (".jev/skills"), else whole. */
export function inWorkspace(path: string, workspace: string): string {
  return workspace !== "" && path.startsWith(`${workspace}/`)
    ? path.slice(workspace.length + 1)
    : path;
}

/** The folder a skill's `SKILL.md` is in. */
export function skillFolder(skill: SkillView): string {
  return skill.path.replace(/\/SKILL\.md$/i, "");
}

/** Where a skill comes from, in words. */
export function skillScopeName(skill: SkillView): string {
  switch (skill.scope) {
    case "project":
      return "This project";
    case "user":
      return "You, every project";
    case "plugin":
      return skill.plugin === null ? "Plugin" : `Plugin ${skill.plugin}`;
  }
}

/** This project / You, every project / Plugins, filtered; empty groups dropped. */
export function skillGroups(
  list: SkillList,
  filter: SkillFilter,
  text: string,
): ListGroup<SkillView, SkillScope>[] {
  const defs: [SkillScope, string, string, string][] = [
    ["project", "This project", ".jev/skills · .claude/skills", ""],
    ["user", "You, every project", list.user_dir ?? "", ""],
    [
      "plugin",
      "Plugins",
      "",
      "Plugin skills can't be removed here; turn them off instead.",
    ],
  ];
  return defs
    .map(([key, title, file, purpose]) => ({
      key,
      title,
      file,
      purpose,
      items: list.skills.filter(
        (s) =>
          s.scope === key &&
          (filter === "all" ||
            (filter === "on" && s.enabled) ||
            (filter === "problems" && s.problem !== null)) &&
          matchesText([s.name, s.description, s.plugin ?? ""], text),
      ),
    }))
    .filter((group) => group.items.length > 0);
}

// ---------------------------------------------------------------- Permissions

export type PermissionFilter = "all" | "editable" | "readonly";

/** All · Editable · Read only, with counts. */
export function permissionFilters(
  list: PermissionList,
): FilterChip<PermissionFilter>[] {
  return chips<PermissionRuleView, PermissionFilter>(list.rules, [
    ["all", "All", () => true],
    ["editable", "Editable", (r) => r.editable],
    ["readonly", "Read only", (r) => !r.editable],
  ]);
}

/** What a rule allows, in plain words. */
export type RuleMeaning = {
  /** "Run any cargo test command". */
  plain: string;
  kind: "Command" | "Edit" | "Read" | "Folder" | "Tool";
  /** "cargo test with any arguments". */
  matches: string;
  /** A short note after it in a row ("Exact command only"), when there is one. */
  note: string | null;
};

function shortPath(path: string, workspace: string): string {
  const clean = path.replace(/^\/\//, "/").replace(/\/\*\*$/, "");
  if (clean.startsWith(`${workspace}/`))
    return clean.slice(workspace.length + 1);
  return homeShort(clean);
}

/** Reads `Bash(cargo test:*)`, `Edit(//…/**)`, `Read(…)` or a folder in plain words. */
export function ruleMeaning(
  rule: PermissionRuleView,
  workspace: string,
): RuleMeaning {
  if (rule.group === "folder") {
    return {
      plain: `Read and edit files in ${rule.rule}`,
      kind: "Folder",
      matches: `Everything under ${rule.rule}`,
      note: "Extra folder agents may use",
    };
  }
  const call = /^(\w+)\((.*)\)$/.exec(rule.rule);
  const tool = call?.[1];
  const arg = call?.[2] ?? "";
  if (tool === "Bash") {
    const any = arg.endsWith(":*");
    const command = any ? arg.slice(0, -2) : arg;
    return any
      ? {
          plain: `Run any ${command} command`,
          kind: "Command",
          matches: `${command} with any arguments`,
          note: null,
        }
      : {
          plain: "Run exactly this command",
          kind: "Command",
          matches: `${command}, exactly`,
          note: "Exact command only",
        };
  }
  if (tool === "Edit" || tool === "Write") {
    const where = shortPath(arg, workspace);
    return {
      plain: `Edit files in ${where}`,
      kind: "Edit",
      matches: `Files under ${where}`,
      note: "Edits in this folder",
    };
  }
  if (tool === "Read") {
    const where = shortPath(arg, workspace);
    return {
      plain: `Read files in ${where}`,
      kind: "Read",
      matches: `Files under ${where}`,
      note: "Extra folder agents may read",
    };
  }
  return {
    plain: tool === undefined ? rule.rule : `Use ${tool}`,
    kind: "Tool",
    matches: rule.rule,
    note: null,
  };
}

/** This project / Extra folders / Yours, all projects, filtered; empty groups dropped. */
export function permissionGroups(
  list: PermissionList,
  filter: PermissionFilter,
  text: string,
): ListGroup<PermissionRuleView, PermissionGroup>[] {
  const fileOf = (group: PermissionGroup, fallback: string): string =>
    list.rules.find((r) => r.group === group)?.source ?? fallback;
  const defs: [PermissionGroup, string, string, string][] = [
    [
      "project",
      "This project",
      fileOf("project", ".claude/settings.local.json"),
      "",
    ],
    [
      "folder",
      "Extra folders",
      fileOf("folder", ".claude/settings.local.json"),
      "",
    ],
    [
      "user",
      "Yours, all projects",
      fileOf("user", "~/.claude/settings.json"),
      "Read only here. Edit them in that file.",
    ],
  ];
  return defs
    .map(([key, title, file, purpose]) => ({
      key,
      title,
      file,
      purpose,
      items: list.rules.filter(
        (r) =>
          r.group === key &&
          (filter === "all" ||
            (filter === "editable" && r.editable) ||
            (filter === "readonly" && !r.editable)) &&
          matchesText([r.rule, ruleMeaning(r, list.workspace).plain], text),
      ),
    }))
    .filter((group) => group.items.length > 0);
}
