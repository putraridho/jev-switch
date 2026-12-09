// The workspace read model: the MCP servers, skills and rules of the chat's folder, as the
// Settings pages show them. Each list loads once (and again when the folder changes or on
// Reload); a change answers the whole list, which replaces the old one.

import type { Outcome } from "../ipc/bindings/Outcome";
import type { WorkspaceClient } from "./client";
import type {
  McpList,
  PermissionList,
  SkillList,
  WorkspaceOutcome,
} from "./types";

/** A list and where its loading stands. */
export type Loaded<T> =
  | { state: "idle" }
  | { state: "loading" }
  | { state: "error"; unsupported: boolean }
  | { state: "ready"; value: T };

/** What a finished reload says in its banner. */
export type ReloadResult = {
  /** "Checked 7 servers: 3 connected, 2 need you." */
  message: string;
  /** Rows whose state changed (tagged ◆ Changed). */
  changed: string[];
  ok: boolean;
};

/** One list with its loader. */
class Area<T> {
  current = $state<Loaded<T>>({ state: "idle" });
  reloading = $state(false);
  /** A first health check after the quick read (rows say "Checking…", no banner). */
  checking = $state(false);
  result = $state<ReloadResult | null>(null);
  /** Bumped when the folder changes: an answer asked for before then is dropped. */
  generation = 0;
  private readonly loader: () => Promise<Outcome<T>>;

  constructor(load: () => Promise<Outcome<T>>) {
    this.loader = load;
  }

  get value(): T | null {
    return this.current.state === "ready" ? this.current.value : null;
  }

  async load(): Promise<void> {
    const asked = this.generation;
    if (this.current.state !== "ready") this.current = { state: "loading" };
    const result: Outcome<T> = await this.loader();
    if (asked === this.generation) this.take(result);
  }

  take(result: Outcome<T>): void {
    this.current =
      result.status === "ok"
        ? { state: "ready", value: result.value }
        : {
            state: "error",
            unsupported: result.error.code === "not_enabled",
          };
  }

  /** Keeps the list a change answered; passes the outcome on. */
  apply<V extends T>(outcome: WorkspaceOutcome<V>): WorkspaceOutcome<V> {
    if (outcome.status === "ok")
      this.current = { state: "ready", value: outcome.value };
    return outcome;
  }

  reset(): void {
    this.generation += 1;
    this.current = { state: "idle" };
    this.result = null;
    this.reloading = false;
    this.checking = false;
  }
}

let client: WorkspaceClient | null = null;
let folder = "";
/** The MCP page asked for health checks: a new folder's servers are checked too. */
let mcpChecked = false;

function need(): WorkspaceClient {
  if (client === null) throw new Error("workspace store used before init");
  return client;
}

// The quick read (health "checking" until a reload); `mcpList(true)` or Reload checks.
const mcp = new Area<McpList>(() => need().mcpList(false));
const skills = new Area<SkillList>(() => need().skillsList());
const permissions = new Area<PermissionList>(() => need().permissionsList());

function plural(n: number, one: string, many: string): string {
  return `${String(n)} ${n === 1 ? one : many}`;
}

export const workspace = {
  mcp,
  skills,
  permissions,
  get client(): WorkspaceClient {
    return need();
  },
  get ready(): boolean {
    return client !== null;
  },
  /** Loads every list that has not been loaded (for the counts and search). The MCP list
      is the quick read (from the configs); its health is checked when its page opens. */
  ensure(): void {
    if (client === null) return;
    for (const area of [mcp, skills, permissions] as const) {
      if (area.current.state === "idle") void area.load();
    }
  },
  /** Asks the providers for each server's health (slow: tens of seconds), once after the
      quick read. */
  async checkMcp(): Promise<void> {
    mcpChecked = true;
    if (mcp.current.state === "idle" || mcp.current.state === "loading")
      await mcp.load();
    const list = mcp.value;
    if (list === null || list.checked || mcp.checking || mcp.reloading) return;
    const asked = mcp.generation;
    mcp.checking = true;
    const result = await need().mcpList(true);
    // Another folder since: its own check runs, this answer is for the old one.
    if (asked !== mcp.generation) return;
    mcp.checking = false;
    // A reload that started meanwhile wins (its answer is newer).
    if (
      result.status === "ok" &&
      mcp.current.state === "ready" &&
      !mcp.value?.checked
    )
      mcp.take(result);
  },
  /** The chat's folder changed: forget the lists of the old one. */
  follow(next: string): void {
    if (next === folder) return;
    folder = next;
    for (const area of [mcp, skills, permissions] as const) area.reset();
    workspace.ensure();
    if (mcpChecked) void workspace.checkMcp();
  },

  /** Approves a project server for Claude (`name`), or checking the project's servers
      (`null`), then checks again. The refusal's reason, or null. */
  async approveMcp(name: string | null): Promise<string | null> {
    const outcome = mcp.apply(await need().mcpApprove(name));
    if (outcome.status === "refused") return outcome.reason;
    await workspace.reloadMcp();
    return null;
  },

  /** Checks every server again ("↻ Reload all", "I've signed in · check again"). */
  async reloadMcp(): Promise<void> {
    const before = mcp.value;
    const asked = mcp.generation;
    mcp.reloading = true;
    mcp.result = null;
    const result = await need().mcpReload();
    if (asked !== mcp.generation) return;
    mcp.reloading = false;
    mcp.take(result);
    const after = mcp.value;
    if (after === null) {
      mcp.result = {
        ok: false,
        changed: [],
        message: "Reload failed. The list shows what was read before.",
      };
      if (before !== null) mcp.current = { state: "ready", value: before };
      return;
    }
    const changed = after.servers
      .filter((s) => {
        const old = before?.servers.find((o) => o.name === s.name);
        return (
          old !== undefined &&
          old.health !== "checking" &&
          old.health !== s.health
        );
      })
      .map((s) => s.name);
    const connected = after.servers.filter(
      (s) => s.health === "connected",
    ).length;
    const needs = after.servers.filter(
      (s) => s.health === "needs_login" || s.health === "failed",
    ).length;
    mcp.result = {
      ok: true,
      changed,
      message: `Checked ${plural(after.servers.length, "server", "servers")}: ${String(connected)} connected, ${plural(needs, "needs", "need")} you.`,
    };
  },

  /** Reads every skill from disk again. */
  async reloadSkills(): Promise<void> {
    const before = skills.value;
    skills.reloading = true;
    skills.result = null;
    const result = await need().skillsList();
    skills.reloading = false;
    if (result.status !== "ok") {
      skills.result = {
        ok: false,
        changed: [],
        message: "Reload failed. The list shows what was read before.",
      };
      return;
    }
    skills.take(result);
    const after = result.value;
    const changed = after.skills
      .filter((s) => {
        const old = before?.skills.find((o) => o.name === s.name);
        return old?.description !== s.description || old.problem !== s.problem;
      })
      .map((s) => s.name);
    const problems = after.skills.filter((s) => s.problem !== null).length;
    skills.result = {
      ok: true,
      changed,
      message: `Reloaded ${plural(after.skills.length, "skill", "skills")} from disk: ${String(changed.length)} changed, ${plural(problems, "has a problem", "have a problem")}. Turns that already started keep the old text.`,
    };
  },

  /** Clears a reload banner. */
  dismiss(area: "mcp" | "skills"): void {
    (area === "mcp" ? mcp : skills).result = null;
  },
};

/** Wires the store to a client; called once at start. */
export function initWorkspace(next: WorkspaceClient): void {
  client = next;
  folder = "";
  mcpChecked = false;
  for (const area of [mcp, skills, permissions] as const) area.reset();
}
