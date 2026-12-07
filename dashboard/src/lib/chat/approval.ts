// Approval focus safety (UI-12): a stray key must never approve a command. Focus starts on
// the panel's heading, and Enter is ignored for the first quarter second, so a message typed
// ahead cannot approve it. A call that reaches outside the working folder starts on Deny and
// offers no "Always allow".

import type { ChatPermissionPrompt } from "../ipc/chat-bindings/ChatPermissionPrompt";

/** How long after the panel opens a key press is still taken as typed ahead. */
export const KEY_GRACE_MS = 250;

/** The lines of a long command shown before "scroll or PgDn to read all". */
export const PREVIEW_LINES = 8;
/** Diff lines an edit approval shows before "N more lines" (chat-approval-edit). */
export const DIFF_PREVIEW_LINES = 6;

/** Whether a key pressed `now` counts (the panel opened at `openedAt`). */
export function keyCounts(openedAt: number, now: number): boolean {
  return now - openedAt >= KEY_GRACE_MS;
}

/** Where focus starts: Deny when the call reaches outside the folder, else the heading. */
export function initialFocus(prompt: ChatPermissionPrompt): "deny" | "heading" {
  return prompt.blocked_path === null ? "heading" : "deny";
}

/** "Always allow" is offered only when policy allows it and the call stays in the folder. */
export function offersAlways(prompt: ChatPermissionPrompt): boolean {
  return prompt.can_always && prompt.blocked_path === null;
}

/** What the agent wants, as the heading says it: "run a command", "edit a file". */
export function wantsTo(tool: string): string {
  const name = (tool.split("__").at(-1) ?? tool).toLowerCase();
  if (["bash", "shell", "exec_command", "run_shell_command"].includes(name))
    return "run a command";
  if (
    ["edit", "multiedit", "apply_patch", "replace", "edit_file"].includes(name)
  )
    return "edit a file";
  if (["write", "write_file"].includes(name)) return "write a file";
  if (name === "webfetch" || name === "web_fetch") return "fetch a page";
  return `use ${tool}`;
}

/** The number of lines in a command, for "42 lines · scroll or PgDn to read all". */
export function lineCount(summary: string): number {
  return summary.split("\n").length;
}
