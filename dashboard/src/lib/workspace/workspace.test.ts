import { describe, expect, it } from "vitest";
import type { Outcome } from "../ipc/bindings/Outcome";
import type { McpList } from "./types";
import { workspaceFixture } from "./fixtures";
import { parseEnv, skillSource, validName } from "./forms";
import {
  matchesText,
  mcpFilters,
  mcpGroups,
  mcpSource,
  mcpStatus,
  mcpSummary,
  mcpUsedBy,
  permissionFilters,
  permissionGroups,
  ruleMeaning,
  skillFilters,
  skillGroups,
} from "./lists";
import { createMockWorkspaceClient, ruleFor, suggestedName } from "./mock";
import { initWorkspace, workspace } from "./store.svelte";
import type { McpServerView } from "./types";

const full = () => workspaceFixture("full");

function settle(): Promise<void> {
  return new Promise<void>((resolve) => {
    setTimeout(resolve, 0);
  });
}

describe("MCP list grouping", () => {
  it("groups by scope with the file, and counts the chips", () => {
    const list = full().mcp;
    const groups = mcpGroups(list, "all", "");
    expect(groups.map((g) => [g.key, g.items.length, g.file])).toEqual([
      ["project", 2, ".mcp.json"],
      ["global", 4, ""],
      ["built_in", 1, ""],
    ]);
    expect(mcpFilters(list).map((c) => [c.value, c.count])).toEqual([
      ["all", 7],
      ["connected", 3],
      ["needs", 2],
      ["off", 2],
    ]);
  });

  it("filters by chip and by text, dropping empty groups", () => {
    const list = full().mcp;
    expect(
      mcpGroups(list, "needs", "").flatMap((g) => g.items.map((s) => s.name)),
    ).toEqual(["linear", "postgres-staging-read-replica-eu-west"]);
    expect(mcpGroups(list, "all", "codex").map((g) => g.key)).toEqual([
      "global",
    ]);
    expect(mcpGroups(list, "off", "github")).toEqual([]);
  });

  it("says each health in words, and shows no tool count it doesn't have", () => {
    const servers: McpServerView[] = full().mcp.servers;
    const at = (i: number): McpServerView => {
      const found = servers[i];
      if (found === undefined) throw new Error("missing server");
      return found;
    };
    const github = at(0);
    const linear = at(2);
    const postgres = at(3);
    const sentry = at(4);
    const docs = at(5);
    expect(mcpStatus(github)).toEqual({ kind: "ok", word: "Connected" });
    expect(mcpSummary(github)).toBe("Connected");
    expect(mcpSummary({ ...github, tool_count: 38 })).toBe("38 tools");
    expect(mcpStatus(linear).kind).toBe("stale");
    expect(mcpStatus(postgres).word).toBe(
      "Failed: connection refused (127.0.0.1:5432)",
    );
    expect(mcpStatus(sentry).word).toBe("Off in Claude's settings");
    expect(mcpStatus(docs).word).toMatch(/Antigravity doesn't report/);
    expect(mcpUsedBy(github)).toBe("Claude, Codex");
  });
});

describe("skills and permissions grouping", () => {
  it("groups skills by where they live and counts on and problems", () => {
    const list = full().skills;
    expect(skillGroups(list, "all", "").map((g) => g.items.length)).toEqual([
      2, 2, 2,
    ]);
    expect(skillFilters(list).map((c) => c.count)).toEqual([6, 4, 1]);
    expect(
      skillGroups(list, "problems", "").flatMap((g) => g.items),
    ).toHaveLength(1);
    expect(skillGroups(list, "all", "wcag")[0]?.items[0]?.name).toBe(
      "svelte-a11y",
    );
  });

  it("groups rules by file and reads them in plain words", () => {
    const list = full().permissions;
    expect(
      permissionGroups(list, "all", "").map((g) => [g.key, g.items.length]),
    ).toEqual([
      ["project", 4],
      ["folder", 1],
      ["user", 2],
    ]);
    expect(permissionFilters(list).map((c) => c.count)).toEqual([7, 5, 2]);
    const rule = (r: string) =>
      ruleMeaning(
        { rule: r, group: "project", source: "", editable: true },
        "/workspace/project",
      ).plain;
    expect(rule("Bash(cargo test:*)")).toBe("Run any cargo test command");
    expect(rule("Bash(git log --oneline -5)")).toBe("Run exactly this command");
    expect(rule("Edit(//workspace/project/dashboard/src/**)")).toBe(
      "Edit files in dashboard/src",
    );
    expect(rule("Read(//home/me/notes/**)")).toBe("Read files in ~/notes");
    expect(rule("WebFetch")).toBe("WebFetch");
    expect(matchesText(["Bash(ls:*)", "Run any ls command"], "any LS")).toBe(
      true,
    );
  });
});

describe("Add forms", () => {
  it("reads the environment box", () => {
    expect(parseEnv("A=1\n\n B_2 = x=y ")).toEqual({
      ok: true,
      vars: [
        { key: "A", value: "1" },
        { key: "B_2", value: " x=y" },
      ],
    });
    expect(parseEnv("A=1\nnot a pair")).toEqual({
      ok: false,
      message: "Line 2 isn't KEY=value.",
    });
  });

  it("builds a skill source only when it is complete", () => {
    expect(skillSource("path", " ~/x ", "")).toEqual({
      kind: "path",
      path: "~/x",
    });
    expect(skillSource("git", "https://g/r.git", "")).toEqual({
      kind: "git",
      url: "https://g/r.git",
      skill: null,
    });
    expect(skillSource("registry", "pdf", "")).toBeNull();
    expect(skillSource("registry", "pdf", "anthropics/skills")).toEqual({
      kind: "registry",
      source: "anthropics/skills",
      skill_id: "pdf",
    });
    expect(validName("my-server_2")).toBe(true);
    expect(validName("my server")).toBe(false);
  });

  it("suggests a name from a URL or a command", () => {
    expect(suggestedName("https://mcp.linear.app/sse")).toBe("linear");
    expect(suggestedName("uvx mcp-server-fetch")).toBe("fetch");
    expect(suggestedName("npx @playwright/mcp@latest --headless")).toBe("mcp");
    expect(suggestedName("node ~/mcp/docs-search/index.js")).toBe("server");
  });

  it("spells rules the way Claude Code reads them", () => {
    expect(
      ruleFor({ kind: "command", command: "npm test", any_args: true }, "/w"),
    ).toBe("Bash(npm test:*)");
    expect(ruleFor({ kind: "edits_in", folder: "src" }, "/w")).toBe(
      "Edit(//w/src/**)",
    );
    expect(ruleFor({ kind: "reads_in", folder: "~/notes" }, "/w")).toBe(
      "Read(/~/notes/**)",
    );
  });
});

describe("mock workspace client keeps the command contract", () => {
  it("answers the quick list with health still to check, then checks", async () => {
    const client = createMockWorkspaceClient(full());
    const quick = await client.mcpList(false);
    expect(quick.status === "ok" && quick.value.checked).toBe(false);
    expect(
      quick.status === "ok" &&
        quick.value.servers.filter((s) => s.health === "checking").length,
    ).toBe(6);
    const checked = await client.mcpList(true);
    expect(checked.status === "ok" && checked.value.checked).toBe(true);
  });

  it("signs in, and the next reload sees it", async () => {
    const client = createMockWorkspaceClient(full());
    expect((await client.mcpLogin("github", null)).status).toBe("refused");
    expect(await client.mcpLogin("linear", null)).toEqual({
      status: "ok",
      value: null,
    });
    const after = await client.mcpReload();
    expect(
      after.status === "ok" &&
        after.value.servers.find((s) => s.name === "linear")?.health,
    ).toBe("connected");
  });

  it("adds and removes servers, refusing taken names", async () => {
    const client = createMockWorkspaceClient(full());
    expect(
      await client.mcpAdd({ name: "github", target: "https://x", env: [] }),
    ).toEqual({ status: "refused", reason: "github is already in .mcp.json." });
    const added = await client.mcpAdd({
      name: "fetch",
      target: "uvx mcp-server-fetch",
      env: [],
    });
    expect(added.status === "ok" && added.value.servers.length).toBe(8);
    const removed = await client.mcpRemove("fetch", null);
    expect(removed.status === "ok" && removed.value.servers.length).toBe(7);
    const preview = await client.mcpPreview("https://mcp.sentry.dev/mcp");
    expect(preview.status === "ok" && preview.value.name_taken).toBe(true);
  });

  it("turns skills off, refuses removing a plugin skill, adds from a folder", async () => {
    const client = createMockWorkspaceClient(full());
    const off = await client.skillsSetEnabled("review-pr", false);
    expect(
      off.status === "ok" &&
        off.value.skills.find((s) => s.name === "review-pr")?.enabled,
    ).toBe(false);
    expect((await client.skillsRemove("pdf")).status).toBe("refused");
    const added = await client.skillsAdd(
      { kind: "path", path: "~/Downloads/strict-review" },
      "user",
      null,
    );
    expect(
      added.status === "ok" &&
        added.value.skills.find((s) => s.name === "strict-review")?.path,
    ).toBe("~/.config/jev-code/skills/strict-review/SKILL.md");
    const found = await client.skillsSearch("review");
    expect(found.status === "ok" && found.value.length).toBe(1);
  });

  it("removes a rule with an undo that puts it back, and keeps user rules", async () => {
    const client = createMockWorkspaceClient(full());
    const removed = await client.permissionsRemove(
      "Bash(pnpm test:*)",
      "project",
    );
    if (removed.status !== "ok") throw new Error("not removed");
    expect(removed.value.list.rules).toHaveLength(6);
    const back = await client.permissionsAdd(removed.value.undo);
    expect(back.status === "ok" && back.value.rules).toHaveLength(7);
    expect((await client.permissionsRemove("Bash(ls:*)", "user")).status).toBe(
      "refused",
    );
    expect(
      await client.permissionsPreview({
        kind: "command",
        command: "npm test",
        any_args: false,
      }),
    ).toEqual({ status: "ok", value: "Bash(npm test)" });
  });

  it("fails the lists of the error fixture", async () => {
    const client = createMockWorkspaceClient(workspaceFixture("error"));
    expect((await client.skillsList()).status).toBe("error");
  });
});

describe("workspace store", () => {
  it("loads quick, checks health in the background, and reports a reload", async () => {
    initWorkspace(createMockWorkspaceClient(full()));
    workspace.follow("/workspace/project");
    await settle();
    expect(workspace.mcp.value?.checked).toBe(false);
    await workspace.checkMcp();
    expect(workspace.mcp.value?.checked).toBe(true);
    expect(workspace.skills.value?.skills).toHaveLength(6);
    await workspace.reloadMcp();
    expect(workspace.mcp.result?.message).toBe(
      "Checked 7 servers: 3 connected, 2 need you.",
    );
    await workspace.reloadSkills();
    expect(workspace.skills.result?.message).toMatch(
      /^Reloaded 6 skills from disk: 0 changed, 1 has a problem/,
    );
    workspace.dismiss("skills");
    expect(workspace.skills.result).toBeNull();
  });

  it("keeps the last list when a reload fails", async () => {
    const script = full();
    initWorkspace(createMockWorkspaceClient(script));
    workspace.follow("/a");
    await settle();
    script.failLists = true;
    await workspace.reloadMcp();
    expect(workspace.mcp.result?.ok).toBe(false);
    expect(workspace.mcp.value).not.toBeNull();
  });
});

describe("MCP states, origins and folders", () => {
  it("counts a server waiting for approval as needing you, and names where a managed one comes from", () => {
    const list = full().mcp;
    const github = list.servers[0];
    if (github === undefined) throw new Error("missing server");
    const waiting: McpServerView = { ...github, health: "needs_approval" };
    expect(mcpStatus(waiting)).toEqual({
      kind: "stale",
      word: "Needs your approval for Claude",
    });
    const withWaiting = {
      ...list,
      servers: [waiting, ...list.servers.slice(1)],
    };
    expect(
      mcpFilters(withWaiting).find((c) => c.value === "needs")?.count,
    ).toBe(3);
    expect(mcpSource({ ...github, origin: "connector" })).toBe("claude.ai");
    expect(mcpSource({ ...github, origin: "plugin" })).toBe("Claude plugin");
  });

  it("drops a slow check's answer when the folder changed meanwhile, and checks the new folder", async () => {
    const script = full();
    const base = createMockWorkspaceClient(script);
    const pending: ((value: Outcome<McpList>) => void)[] = [];
    let checks = 0;
    initWorkspace({
      ...base,
      mcpList: (check) => {
        if (!check) return base.mcpList(false);
        checks += 1;
        return new Promise((resolve) => {
          pending.push(resolve);
        });
      },
    });
    workspace.follow("/old");
    await settle();
    const oldCheck = workspace.checkMcp();
    await settle();
    workspace.follow("/new");
    await settle();
    expect(checks).toBe(2);
    const stale: McpList = {
      ...script.mcp,
      workspace: "/old",
      checked: true,
      servers: [],
    };
    pending[0]?.({ status: "ok", value: stale });
    await oldCheck;
    expect(workspace.mcp.value?.servers.length).toBeGreaterThan(0);
    expect(workspace.mcp.value?.workspace).not.toBe("/old");
    expect(workspace.mcp.checking).toBe(true);
  });

  it("approves checking a project's servers, and one server for Claude", async () => {
    const script = full();
    script.mcp.project_checkable = false;
    const github = script.mcp.servers[0];
    if (github === undefined) throw new Error("missing server");
    github.health = "needs_approval";
    initWorkspace(createMockWorkspaceClient(script));
    workspace.follow("/w");
    await settle();
    expect(workspace.mcp.value?.project_checkable).toBe(false);
    expect(await workspace.approveMcp(null)).toBeNull();
    expect(workspace.mcp.value?.project_checkable).toBe(true);
    expect(await workspace.approveMcp("github")).toBeNull();
    expect(
      workspace.mcp.value?.servers.find((s) => s.name === "github")?.health,
    ).not.toBe("needs_approval");
    expect(await workspace.approveMcp("linear")).toMatch(/isn't in/);
  });
});
