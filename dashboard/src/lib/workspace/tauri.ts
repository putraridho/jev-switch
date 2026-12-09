// The real workspace client: one `invoke` per backend command (`client.ts`). Argument
// names follow the Rust parameters (Tauri camel-cases them: `check`, `target`, `request`,
// `name`, `scope`, `source`, `enabled`, `query`, `rule`, `group`).

import { invoke, type InvokeArgs } from "@tauri-apps/api/core";
import type { Outcome } from "../ipc/bindings/Outcome";
import type { WorkspaceClient } from "./client";
import type { WorkspaceOutcome } from "./types";

function list<T>(command: string, args?: InvokeArgs): Promise<Outcome<T>> {
  return invoke<Outcome<T>>(command, args).catch((): Outcome<T> => ({
    status: "error",
    error: { code: "internal" },
  }));
}

function change<T>(
  command: string,
  args: InvokeArgs,
): Promise<WorkspaceOutcome<T>> {
  return invoke<WorkspaceOutcome<T>>(command, args).catch(
    (): WorkspaceOutcome<T> => ({
      status: "refused",
      reason: "Flashboard couldn't do that. Try again.",
    }),
  );
}

/** The client the real app uses once the workspace commands are in the backend. */
export function createTauriWorkspaceClient(): WorkspaceClient {
  return {
    mcpList: (check) => list("mcp_list", { check }),
    mcpReload: () => list("mcp_reload"),
    mcpPreview: (target) => change("mcp_preview", { target }),
    mcpAdd: (request) => change("mcp_add", { request }),
    mcpRemove: (name, scope) => change("mcp_remove", { name, scope }),
    mcpLogin: (name, scope) => change("mcp_login", { name, scope }),
    mcpApprove: (name) => change("mcp_approve", { name }),
    skillsList: () => list("skills_list"),
    skillsPreview: (source) => change("skills_preview", { source }),
    skillsAdd: (source, target, name) =>
      change("skills_add", { source, target, name }),
    skillsRemove: (name) => change("skills_remove", { name }),
    skillsSetEnabled: (name, enabled) =>
      change("skills_set_enabled", { name, enabled }),
    skillsSearch: (query) => change("skills_search", { query }),
    permissionsList: () => list("permissions_list"),
    permissionsPreview: (request) => change("permissions_preview", { request }),
    permissionsAdd: (request) => change("permissions_add", { request }),
    permissionsRemove: (rule, group) =>
      change("permissions_remove", { rule, group }),
  };
}
