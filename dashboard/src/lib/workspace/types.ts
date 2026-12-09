// The workspace settings of the chat's folder (MCP servers, skills, permission rules): the
// types the backend generates (ts-rs, `src/lib/ipc/chat-bindings/`), in one place for the
// workspace pages.

export type { McpTransport } from "../ipc/chat-bindings/McpTransport";
export type { McpGroup } from "../ipc/chat-bindings/McpGroup";
export type { McpScope } from "../ipc/chat-bindings/McpScope";
export type { McpOrigin } from "../ipc/chat-bindings/McpOrigin";
export type { McpHealth } from "../ipc/chat-bindings/McpHealth";
export type { McpPresence } from "../ipc/chat-bindings/McpPresence";
export type { McpServerView } from "../ipc/chat-bindings/McpServerView";
export type { McpList } from "../ipc/chat-bindings/McpList";
export type { McpEnvVar } from "../ipc/chat-bindings/McpEnvVar";
export type { McpAddRequest } from "../ipc/chat-bindings/McpAddRequest";
export type { McpTargetPreview } from "../ipc/chat-bindings/McpTargetPreview";
export type { SkillScope } from "../ipc/chat-bindings/SkillScope";
export type { SkillView } from "../ipc/chat-bindings/SkillView";
export type { SkillList } from "../ipc/chat-bindings/SkillList";
export type { SkillSource } from "../ipc/chat-bindings/SkillSource";
export type { SkillTarget } from "../ipc/chat-bindings/SkillTarget";
export type { SkillPreview } from "../ipc/chat-bindings/SkillPreview";
export type { SkillRegistryEntry } from "../ipc/chat-bindings/SkillRegistryEntry";
export type { PermissionGroup } from "../ipc/chat-bindings/PermissionGroup";
export type { PermissionRuleView } from "../ipc/chat-bindings/PermissionRuleView";
export type { PermissionList } from "../ipc/chat-bindings/PermissionList";
export type { PermissionRequest } from "../ipc/chat-bindings/PermissionRequest";
export type { PermissionRemoved } from "../ipc/chat-bindings/PermissionRemoved";
export type { WorkspaceOutcome } from "../ipc/chat-bindings/WorkspaceOutcome";
