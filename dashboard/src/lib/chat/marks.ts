// Session marks (decision 4): pin, tag and archive a saved session from the sessions list,
// the same marks as the terminal's `/sessions` (`chat_mark_session`). Archived sessions are
// left out of the default history and listed on their own (`chat_history` with `archived`).

import type { ChatSessionMark } from "../ipc/chat-bindings/ChatSessionMark";

/** A tag as the terminal keeps it: one lowercase word; `null` when nothing is left. */
export function normalizeTag(text: string): string | null {
  const word = text
    .trim()
    .toLowerCase()
    .replace(/^#/, "")
    .replace(/[^\p{L}\p{N}_-]+/gu, "-")
    .replace(/^-+|-+$/g, "");
  return word === "" ? null : word.slice(0, 32);
}

/** What the list announces after a mark is saved. */
export function markSpoken(mark: ChatSessionMark): string {
  switch (mark.kind) {
    case "pin":
      return mark.on ? "Pinned" : "Unpinned";
    case "archive":
      return mark.on ? "Archived" : "Unarchived";
    case "tag":
      return `Tagged ${mark.tag}`;
    case "untag":
      return `Removed tag ${mark.tag}`;
  }
}
