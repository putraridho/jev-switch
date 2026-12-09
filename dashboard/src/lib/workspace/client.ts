// The seam the workspace pages (MCP servers, Skills, Permissions) talk through. One small
// interface per area (a page depends only on what it uses); `WorkspaceClient` is all three.
// Every method maps to one backend command of the same name in snake case (`mcpList` ->
// `mcp_list`), so the Tauri adapter is a thin `invoke` per method (`tauri.ts`).
//
// Lists answer `Outcome` (a failure is a typed `CommandError`); changes answer
// `WorkspaceOutcome` (a refusal carries the reason in words to show).

import type { Outcome } from "../ipc/bindings/Outcome";
import type {
  McpAddRequest,
  McpList,
  McpScope,
  McpTargetPreview,
  PermissionGroup,
  PermissionList,
  PermissionRemoved,
  PermissionRequest,
  SkillList,
  SkillPreview,
  SkillRegistryEntry,
  SkillSource,
  SkillTarget,
  WorkspaceOutcome,
} from "./types";

/** MCP servers of the chat's folder. */
export interface McpClient {
  /** The servers; with `check`, their health is asked of the providers (slow). */
  mcpList(check: boolean): Promise<Outcome<McpList>>;
  /** Forgets kept health answers and checks every server again. */
  mcpReload(): Promise<Outcome<McpList>>;
  /** What a pasted URL or command would add. */
  mcpPreview(target: string): Promise<WorkspaceOutcome<McpTargetPreview>>;
  /** Adds a server: to the project's `.mcp.json`, or with keys to Claude's local config. */
  mcpAdd(request: McpAddRequest): Promise<WorkspaceOutcome<McpList>>;
  /** Takes a server out of `scope` (or the one place it is configured). */
  mcpRemove(
    name: string,
    scope: McpScope | null,
  ): Promise<WorkspaceOutcome<McpList>>;
  /** Starts the provider's sign-in (it opens the browser) and returns at once. */
  /** Approves a project server for Claude (`name`), or checking the project's servers as
      `.mcp.json` stands now (`null`). */
  mcpApprove(name: string | null): Promise<WorkspaceOutcome<McpList>>;
  mcpLogin(
    name: string,
    scope: McpScope | null,
  ): Promise<WorkspaceOutcome<null>>;
}

/** Skills of the chat's folder. */
export interface SkillsClient {
  /** The skills, read again from disk (also "Reload"). */
  skillsList(): Promise<Outcome<SkillList>>;
  /** The skill a source holds, before it is added. */
  skillsPreview(source: SkillSource): Promise<WorkspaceOutcome<SkillPreview>>;
  skillsAdd(
    source: SkillSource,
    target: SkillTarget,
    name: string | null,
  ): Promise<WorkspaceOutcome<SkillList>>;
  /** Deletes a project or user skill (plugin skills are turned off instead). */
  skillsRemove(name: string): Promise<WorkspaceOutcome<SkillList>>;
  skillsSetEnabled(
    name: string,
    enabled: boolean,
  ): Promise<WorkspaceOutcome<SkillList>>;
  /** skills.sh: matches for `query`, or the most installed. */
  skillsSearch(
    query: string | null,
  ): Promise<WorkspaceOutcome<SkillRegistryEntry[]>>;
}

/** Permission rules of the chat's folder. */
export interface PermissionsClient {
  permissionsList(): Promise<Outcome<PermissionList>>;
  /** The rule a New rule form would save ("Bash(npm test:*)"), checked. */
  permissionsPreview(
    request: PermissionRequest,
  ): Promise<WorkspaceOutcome<string>>;
  permissionsAdd(
    request: PermissionRequest,
  ): Promise<WorkspaceOutcome<PermissionList>>;
  /** Removes at once; the answer holds what puts it back. */
  permissionsRemove(
    rule: string,
    group: PermissionGroup,
  ): Promise<WorkspaceOutcome<PermissionRemoved>>;
}

/** Everything the workspace pages use. */
export interface WorkspaceClient
  extends McpClient, SkillsClient, PermissionsClient {}
