// What the mock workspace client answers with, for the browser (`pnpm dev`, the screen
// tests) and the unit tests. Named from the URL fragment: `#workspace=empty`.
//
//   full       every state a row can be in (the design's lists)
//   empty      nothing configured anywhere
//   error      the lists cannot be read
//   reloading  a reload (or a sign-in check) never finishes, to show "Checking…"
//   changed    svelte-a11y's SKILL.md was edited on disk: a reload finds it changed

import type {
  McpList,
  McpServerView,
  PermissionList,
  SkillList,
} from "./types";

/** A named workspace state. */
export type WorkspaceFixtureName =
  "full" | "empty" | "error" | "reloading" | "changed";

export const workspaceFixtureNames: readonly WorkspaceFixtureName[] = [
  "full",
  "empty",
  "error",
  "reloading",
  "changed",
];

/** Everything one mock answers from. */
export type WorkspaceScript = {
  mcp: McpList;
  skills: SkillList;
  permissions: PermissionList;
  /** Lists fail to load. */
  failLists: boolean;
  /** Reload and the sign-in check never finish. */
  hangReload: boolean;
  /** A skill whose description reads differently from the second read on. */
  editedSkill: { name: string; description: string } | null;
};

const folder = "/workspace/project";

const servers: McpServerView[] = [
  {
    name: "github",
    group: "project",
    transport: "http",
    target: "https://api.githubcopilot.com/mcp/",
    origin: "config",
    health: "connected",
    reason: null,
    presences: [
      { scope: "claude", health: "connected", reason: null },
      { scope: "codex", health: "connected", reason: null },
    ],
    login_scopes: [],
    removable_from: ["project"],
    tool_count: null,
  },
  {
    name: "playwright",
    group: "project",
    transport: "stdio",
    target: "npx @playwright/mcp@latest --headless",
    origin: "config",
    health: "connected",
    reason: null,
    presences: [
      { scope: "claude", health: "connected", reason: null },
      { scope: "codex", health: "connected", reason: null },
    ],
    login_scopes: [],
    removable_from: ["project"],
    tool_count: null,
  },
  {
    name: "linear",
    group: "global",
    transport: "http",
    target: "https://mcp.linear.app/sse",
    origin: "config",
    health: "needs_login",
    reason: null,
    presences: [{ scope: "claude", health: "needs_login", reason: null }],
    login_scopes: ["claude"],
    removable_from: ["claude"],
    tool_count: null,
  },
  {
    name: "postgres-staging-read-replica-eu-west",
    group: "global",
    transport: "stdio",
    target: "uvx mcp-server-postgres postgres://ro@127.0.0.1:5432/app",
    origin: "config",
    health: "failed",
    reason: "connection refused (127.0.0.1:5432)",
    presences: [
      {
        scope: "codex",
        health: "failed",
        reason: "connection refused (127.0.0.1:5432)",
      },
    ],
    login_scopes: [],
    removable_from: ["codex"],
    tool_count: null,
  },
  {
    name: "sentry",
    group: "global",
    transport: "http",
    target: "https://mcp.sentry.dev/mcp",
    origin: "config",
    health: "disabled",
    reason: null,
    presences: [{ scope: "claude", health: "disabled", reason: null }],
    login_scopes: ["claude"],
    removable_from: ["claude"],
    tool_count: null,
  },
  {
    name: "docs-search",
    group: "global",
    transport: "stdio",
    target: "node ~/mcp/docs-search/index.js",
    origin: "config",
    health: "not_checked",
    reason: null,
    presences: [{ scope: "gemini", health: "not_checked", reason: null }],
    login_scopes: [],
    removable_from: ["gemini"],
    tool_count: null,
  },
  {
    name: "jev-orchestrate",
    group: "built_in",
    transport: "stdio",
    target: "built in",
    origin: "config",
    health: "connected",
    reason: null,
    presences: [{ scope: "orchestrate", health: "connected", reason: null }],
    login_scopes: [],
    removable_from: [],
    tool_count: null,
  },
];

const skills: SkillList = {
  workspace: folder,
  project_dir: `${folder}/.jev/skills`,
  user_dir: "~/.config/jev-code/skills",
  problems: [],
  skills: [
    {
      name: "review-pr",
      description:
        "Strict PR review: UI/UX consistency, tests and accessibility, with file links",
      scope: "project",
      plugin: null,
      enabled: true,
      path: `${folder}/.jev/skills/review-pr/SKILL.md`,
      problem: null,
    },
    {
      name: "release-notes",
      description: "Writes release notes from merged PRs since the last tag",
      scope: "project",
      plugin: null,
      enabled: true,
      path: `${folder}/.claude/skills/release-notes/SKILL.md`,
      problem: null,
    },
    {
      name: "svelte-a11y",
      description:
        "Checks Svelte components against WCAG 2.2 AA and suggests fixes",
      scope: "user",
      plugin: null,
      enabled: true,
      path: "~/.config/jev-code/skills/svelte-a11y/SKILL.md",
      problem: null,
    },
    {
      name: "legacy-vm-deploy-with-blue-green-and-rollback",
      description: "",
      scope: "user",
      plugin: null,
      enabled: false,
      path: "~/.config/jev-code/skills/legacy-vm-deploy/SKILL.md",
      problem:
        "SKILL.md has no description, so models can't tell when to use it",
    },
    {
      name: "commit-style",
      description: "Writes commit messages in this repository's own style",
      scope: "plugin",
      plugin: "jev-git 1.2",
      enabled: true,
      path: "~/.config/jev-code/extensions/jev-git/skills/commit-style/SKILL.md",
      problem: null,
    },
    {
      name: "pdf",
      description: "Read, split, merge and fill PDF files",
      scope: "plugin",
      plugin: "anthropic-skills",
      enabled: false,
      path: "~/.config/jev-code/extensions/anthropic-skills/pdf/SKILL.md",
      problem: null,
    },
  ],
};

const permissions: PermissionList = {
  workspace: folder,
  problems: [],
  rules: [
    {
      rule: "Bash(cargo test:*)",
      group: "project",
      source: ".claude/settings.local.json",
      editable: true,
    },
    {
      rule: "Bash(pnpm test:*)",
      group: "project",
      source: ".claude/settings.local.json",
      editable: true,
    },
    {
      rule: "Bash(git log --oneline -5)",
      group: "project",
      source: ".claude/settings.local.json",
      editable: true,
    },
    {
      rule: `Edit(/${folder}/dashboard/src/**)`,
      group: "project",
      source: ".claude/settings.local.json",
      editable: true,
    },
    {
      rule: "~/notes",
      group: "folder",
      source: ".claude/settings.local.json",
      editable: true,
    },
    {
      rule: "Bash(ls:*)",
      group: "user",
      source: "~/.claude/settings.json",
      editable: false,
    },
    {
      rule: "Bash(rg:*)",
      group: "user",
      source: "~/.claude/settings.json",
      editable: false,
    },
  ],
};

function script(name: WorkspaceFixtureName): WorkspaceScript {
  const empty = name === "empty";
  return {
    mcp: {
      workspace: folder,
      project_file: ".mcp.json",
      project_checkable: true,
      servers: empty ? [] : structuredClone(servers),
      checked: !empty,
    },
    skills: empty
      ? { ...structuredClone(skills), skills: [] }
      : structuredClone(skills),
    permissions: empty
      ? { ...structuredClone(permissions), rules: [] }
      : structuredClone(permissions),
    failLists: name === "error",
    hangReload: name === "reloading",
    editedSkill:
      name === "changed"
        ? {
            name: "svelte-a11y",
            description:
              "Checks Svelte components against WCAG 2.2 AA and fixes what it can",
          }
        : null,
  };
}

/** A fresh script for a fixture (each call is a new copy a mock may change). */
export function workspaceFixture(name: WorkspaceFixtureName): WorkspaceScript {
  return script(name);
}
