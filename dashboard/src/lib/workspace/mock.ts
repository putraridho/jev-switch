// The mock workspace client: the browser (`pnpm dev`, the screen tests) and the unit tests
// run on it. It keeps the contract of the real commands (`client.ts`): a change answers
// the whole list after it, a refusal changes nothing and says why, sign-in returns at once
// and the next reload sees it. It never makes a request.

import type { Outcome } from "../ipc/bindings/Outcome";
import type { WorkspaceClient } from "./client";
import type { WorkspaceScript } from "./fixtures";
import type {
  McpScope,
  McpServerView,
  McpTransport,
  PermissionGroup,
  PermissionRequest,
  PermissionRuleView,
  SkillPreview,
  SkillRegistryEntry,
  SkillSource,
  SkillView,
  WorkspaceOutcome,
} from "./types";

/** How the mock behaves beyond its script. */
export type MockWorkspaceOptions = {
  /** How long a reload or a change takes, so "Checking…" can be seen (0 in unit tests). */
  delayMs?: number;
};

const NAME = /^[A-Za-z0-9_-]+$/;

const registry: readonly SkillRegistryEntry[] = [
  {
    skill_id: "frontend-design",
    name: "frontend-design",
    source: "anthropics/skills",
    installs: 48210,
  },
  {
    skill_id: "pdf",
    name: "pdf",
    source: "anthropics/skills",
    installs: 39004,
  },
  {
    skill_id: "strict-review",
    name: "strict-review",
    source: "jev-dev/skills",
    installs: 1203,
  },
];

const sampleBody =
  "Review the pull request as a demanding senior reviewer. Read every changed file; report bugs first, then consistency.";

function ok<T>(value: T): WorkspaceOutcome<T> {
  return { status: "ok", value };
}

function refused<T>(reason: string): WorkspaceOutcome<T> {
  return { status: "refused", reason };
}

/** The name a pasted URL or command suggests: `https://mcp.linear.app/sse` -> `linear`. */
export function suggestedName(target: string): string {
  const text = target.trim();
  if (/^https?:\/\//.test(text)) {
    const host = text.replace(/^https?:\/\//, "").split(/[/:?#]/)[0] ?? "";
    const parts = host
      .split(".")
      .filter((part) => !["mcp", "api", "www"].includes(part));
    return (parts.length > 1 ? parts[parts.length - 2] : parts[0]) ?? "server";
  }
  const words = text.split(/\s+/).filter((word) => !word.startsWith("-"));
  const runner = ["npx", "uvx", "node", "python", "python3", "bunx", "pnpm"];
  const word =
    words.find((item, at) => at > 0 || !runner.includes(item)) ?? "server";
  const last = word.split("/").pop() ?? word;
  const bare = last
    .replace(/@[^@]*$/, "")
    .replace(/\.(js|py|ts)$/, "")
    .replace(/^mcp-server-/, "")
    .replace(/^server-/, "")
    .replace(/-mcp$/, "");
  const name = bare.replace(/[^A-Za-z0-9_-]/g, "-");
  return name === "" || name === "index" ? "server" : name;
}

function transportOf(target: string): McpTransport {
  return /^https?:\/\//.test(target.trim()) ? "http" : "stdio";
}

/** The rule a New rule form saves (the same spelling Claude Code reads). */
export function ruleFor(request: PermissionRequest, folder: string): string {
  const absolute = (path: string): string => {
    const clean = path.trim().replace(/\/+$/, "");
    if (clean.startsWith("/") || clean.startsWith("~")) return clean;
    return `${folder}/${clean}`;
  };
  switch (request.kind) {
    case "command":
      return request.any_args
        ? `Bash(${request.command.trim()}:*)`
        : `Bash(${request.command.trim()})`;
    case "edits_in":
      return `Edit(/${absolute(request.folder)}/**)`;
    case "reads_in":
      return `Read(/${absolute(request.folder)}/**)`;
    case "rule":
      return request.rule.trim();
    case "folder":
      return absolute(request.path);
  }
}

function requestText(request: PermissionRequest): string {
  switch (request.kind) {
    case "command":
      return request.command;
    case "edits_in":
    case "reads_in":
      return request.folder;
    case "rule":
      return request.rule;
    case "folder":
      return request.path;
  }
}

/** A mock that answers from (and changes) `script`. */
export function createMockWorkspaceClient(
  script: WorkspaceScript,
  options: MockWorkspaceOptions = {},
): WorkspaceClient {
  const delay = options.delayMs ?? 0;
  const signedIn = new Set<string>();
  const mcp = script.mcp;
  const skills = script.skills;
  const permissions = script.permissions;

  function later<T>(value: T): Promise<T> {
    if (delay === 0) return Promise.resolve(value);
    return new Promise((resolve) => {
      setTimeout(() => {
        resolve(value);
      }, delay);
    });
  }

  function never<T>(): Promise<T> {
    return new Promise<T>(() => undefined);
  }

  function listOutcome<T>(value: T): Promise<Outcome<T>> {
    if (script.failLists)
      return Promise.resolve({ status: "error", error: { code: "io" } });
    return Promise.resolve({ status: "ok", value: structuredClone(value) });
  }

  function check(server: McpServerView): McpServerView {
    if (server.health === "needs_login" && signedIn.has(server.name)) {
      return {
        ...server,
        health: "connected",
        presences: server.presences.map((p) => ({
          ...p,
          health: "connected",
        })),
      };
    }
    return server;
  }

  function previewSkill(source: SkillSource): WorkspaceOutcome<SkillPreview> {
    const taken = (name: string): boolean =>
      skills.skills.some((skill) => skill.name === name);
    switch (source.kind) {
      case "path": {
        const path = source.path.trim();
        if (path === "") return refused("Enter a folder or a SKILL.md to add.");
        const known = skills.skills.find((skill) => skill.path === path);
        if (known !== undefined) {
          return ok({
            name: known.name,
            description: known.description,
            body: `---\nname: ${known.name}\ndescription: ${known.description}\n---\nRun the type check and the tests\nthat touch changed files.`,
            files: 1,
            skipped: 0,
            name_taken: true,
          });
        }
        if (!path.startsWith("/") && !path.startsWith("~/"))
          return refused("Use a full path, or one that starts with ~/.");
        const name =
          path
            .replace(/\/SKILL\.md$/i, "")
            .split("/")
            .filter((part) => part !== "")
            .pop() ?? "skill";
        return ok({
          name,
          description: sampleBody,
          body: sampleBody,
          files: 2,
          skipped: 0,
          name_taken: taken(name),
        });
      }
      case "git": {
        const url = source.url.trim();
        if (!/^(https:\/\/|ssh:\/\/|git@)/.test(url))
          return refused("Use an https://, ssh:// or git@ address.");
        const name =
          source.skill ??
          url
            .replace(/\.git$/, "")
            .split(/[/:]/)
            .pop() ??
          "skill";
        return ok({
          name,
          description: sampleBody,
          body: sampleBody,
          files: 3,
          skipped: 1,
          name_taken: taken(name),
        });
      }
      case "registry": {
        const entry = registry.find(
          (item) =>
            item.skill_id === source.skill_id && item.source === source.source,
        );
        if (entry === undefined)
          return refused("That skill isn't on skills.sh.");
        return ok({
          name: entry.name,
          description: sampleBody,
          body: sampleBody,
          files: 4,
          skipped: 0,
          name_taken: taken(entry.name),
        });
      }
    }
  }

  function permissionList(): WorkspaceOutcome<typeof permissions> {
    return ok(structuredClone(permissions));
  }

  return {
    mcpList: (doCheck) => {
      if (!doCheck) {
        // The quick read: what the configs say, health not asked yet.
        return listOutcome({
          ...mcp,
          checked: false,
          servers: mcp.servers.map((server) =>
            server.group === "built_in"
              ? server
              : { ...server, health: "checking" as const },
          ),
        });
      }
      mcp.servers = mcp.servers.map(check);
      mcp.checked = true;
      return later(
        script.failLists
          ? { status: "error", error: { code: "io" } }
          : { status: "ok", value: structuredClone(mcp) },
      );
    },
    mcpReload: () => {
      if (script.hangReload) return never();
      if (script.failLists)
        return later({ status: "error", error: { code: "io" } });
      mcp.servers = mcp.servers.map(check);
      mcp.checked = true;
      return later({ status: "ok", value: structuredClone(mcp) });
    },
    mcpPreview: (target) => {
      const text = target.trim();
      if (text === "")
        return Promise.resolve(
          refused("Paste an https:// URL or the command that starts it."),
        );
      const name = suggestedName(text);
      const transport = transportOf(text);
      return Promise.resolve(
        ok({
          transport,
          suggested_name: name,
          about:
            transport === "http"
              ? "over http"
              : `runs locally (${text.split(/\s+/)[0] ?? "command"})`,
          name_taken: mcp.servers.some((server) => server.name === name),
        }),
      );
    },
    mcpAdd: (request) => {
      if (!NAME.test(request.name))
        return Promise.resolve(
          refused("Use letters, digits, - and _ in the name."),
        );
      if (request.target.trim() === "")
        return Promise.resolve(
          refused("Paste an https:// URL or the command that starts it."),
        );
      if (mcp.servers.some((server) => server.name === request.name))
        return Promise.resolve(
          refused(`${request.name} is already in ${mcp.project_file}.`),
        );
      mcp.servers = [
        ...mcp.servers,
        {
          name: request.name,
          group: "project",
          transport: transportOf(request.target),
          target: request.target.trim(),
          origin: "config",
          health: "not_checked",
          reason: null,
          presences: [],
          login_scopes: [],
          removable_from: ["project"],
          tool_count: null,
        },
      ];
      return later(ok(structuredClone(mcp)));
    },
    mcpRemove: (name, scope) => {
      const server = mcp.servers.find((item) => item.name === name);
      if (server === undefined)
        return Promise.resolve(refused(`${name} isn't configured here.`));
      const from: McpScope | undefined = scope ?? server.removable_from[0];
      if (from === undefined || !server.removable_from.includes(from))
        return Promise.resolve(refused(`${name} can't be removed here.`));
      mcp.servers = mcp.servers.filter((item) => item.name !== name);
      return later(ok(structuredClone(mcp)));
    },
    mcpApprove: (name) => {
      if (name === null) {
        mcp.project_checkable = true;
        return later(ok(structuredClone(mcp)));
      }
      const server = mcp.servers.find((item) => item.name === name);
      if (server?.group !== "project")
        return Promise.resolve(
          refused(`${name} isn't in ${mcp.project_file}.`),
        );
      mcp.servers = mcp.servers.map((item) =>
        item.name === name && item.health === "needs_approval"
          ? { ...item, health: "not_checked" as const }
          : item,
      );
      return later(ok(structuredClone(mcp)));
    },
    mcpLogin: (name, scope) => {
      const server = mcp.servers.find((item) => item.name === name);
      const through = scope ?? server?.login_scopes[0];
      if (
        server === undefined ||
        through === undefined ||
        !server.login_scopes.includes(through)
      )
        return Promise.resolve(
          refused(`${name} can't sign in from Flashboard.`),
        );
      signedIn.add(name);
      return Promise.resolve(ok(null));
    },

    skillsList: () => {
      const outcome = listOutcome(skills);
      const edited = script.editedSkill;
      if (edited !== null)
        skills.skills = skills.skills.map((skill) =>
          skill.name === edited.name
            ? { ...skill, description: edited.description }
            : skill,
        );
      return outcome;
    },
    skillsPreview: (source) => Promise.resolve(previewSkill(source)),
    skillsAdd: (source, target, name) => {
      const preview = previewSkill(source);
      if (preview.status === "refused") return Promise.resolve(preview);
      const chosen = name ?? preview.value.name;
      if (!NAME.test(chosen))
        return Promise.resolve(
          refused("Use letters, digits, - and _ in the name."),
        );
      if (skills.skills.some((skill) => skill.name === chosen))
        return Promise.resolve(
          refused(`A skill called ${chosen} already exists.`),
        );
      const dir = target === "project" ? skills.project_dir : skills.user_dir;
      if (dir === null)
        return Promise.resolve(refused("There is no home folder to add to."));
      const added: SkillView = {
        name: chosen,
        description: preview.value.description,
        scope: target,
        plugin: null,
        enabled: true,
        path: `${dir}/${chosen}/SKILL.md`,
        problem: null,
      };
      skills.skills = [...skills.skills, added];
      return later(ok(structuredClone(skills)));
    },
    skillsRemove: (name) => {
      const skill = skills.skills.find((item) => item.name === name);
      if (skill === undefined)
        return Promise.resolve(refused(`${name} isn't here.`));
      if (skill.scope === "plugin")
        return Promise.resolve(
          refused("Plugin skills can't be removed; turn them off instead."),
        );
      skills.skills = skills.skills.filter((item) => item.name !== name);
      return later(ok(structuredClone(skills)));
    },
    skillsSetEnabled: (name, enabled) => {
      const skill = skills.skills.find((item) => item.name === name);
      if (skill === undefined)
        return Promise.resolve(refused(`${name} isn't here.`));
      skill.enabled = enabled;
      return Promise.resolve(ok(structuredClone(skills)));
    },
    skillsSearch: (query) => {
      const q = (query ?? "").trim().toLowerCase();
      return Promise.resolve(
        ok(
          registry.filter(
            (entry) =>
              q === "" ||
              entry.name.includes(q) ||
              entry.source.toLowerCase().includes(q),
          ),
        ),
      );
    },

    permissionsList: () => listOutcome(permissions),
    permissionsPreview: (request) => {
      if (requestText(request).trim() === "")
        return Promise.resolve(
          refused(
            request.kind === "command"
              ? "Enter the command to allow."
              : "Enter a folder.",
          ),
        );
      return Promise.resolve(ok(ruleFor(request, permissions.workspace)));
    },
    permissionsAdd: (request) => {
      if (requestText(request).trim() === "")
        return Promise.resolve(refused("Enter something to allow."));
      const rule = ruleFor(request, permissions.workspace);
      const group: PermissionGroup =
        request.kind === "folder" ? "folder" : "project";
      if (
        permissions.rules.some(
          (item) => item.rule === rule && item.group === group,
        )
      )
        return Promise.resolve(refused(`${rule} is already allowed.`));
      const added: PermissionRuleView = {
        rule,
        group,
        source: ".claude/settings.local.json",
        editable: true,
      };
      permissions.rules = [...permissions.rules, added];
      return Promise.resolve(permissionList());
    },
    permissionsRemove: (rule, group) => {
      const found = permissions.rules.find(
        (item) => item.rule === rule && item.group === group,
      );
      if (found === undefined)
        return Promise.resolve(refused(`${rule} isn't in the list.`));
      if (!found.editable)
        return Promise.resolve(
          refused(`Edit ${found.source} to remove this rule.`),
        );
      permissions.rules = permissions.rules.filter((item) => item !== found);
      const undo: PermissionRequest =
        group === "folder"
          ? { kind: "folder", path: rule }
          : { kind: "rule", rule };
      return Promise.resolve(ok({ list: structuredClone(permissions), undo }));
    },
  };
}
