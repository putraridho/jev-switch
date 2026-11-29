// The sessions list: saved sessions grouped by when they were last used (Today, Yesterday,
// Previous 7 days, Previous 30 days, then by month), filtered by what's typed.

import type { ChatHistoryEntry } from "../ipc/chat-bindings/ChatHistoryEntry";

/** One heading and the sessions under it. */
export interface HistoryGroup {
  label: string;
  entries: ChatHistoryEntry[];
}

const DAY_MS = 86_400_000;

function startOfDay(ms: number): number {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** The heading a session saved at `savedMs` goes under, seen at `nowMs` (local time). */
export function groupLabel(
  savedMs: number,
  nowMs: number,
  locale?: string,
): string {
  const today = startOfDay(nowMs);
  if (savedMs >= today) return "Today";
  if (savedMs >= today - DAY_MS) return "Yesterday";
  if (savedMs >= today - 7 * DAY_MS) return "Previous 7 days";
  if (savedMs >= today - 30 * DAY_MS) return "Previous 30 days";
  const saved = new Date(savedMs);
  const sameYear = saved.getFullYear() === new Date(nowMs).getFullYear();
  return saved.toLocaleDateString(locale, {
    month: "long",
    ...(sameYear ? {} : { year: "numeric" }),
  });
}

/** Sessions in order under their headings; pinned ones first, under "Pinned". */
export function groupHistory(
  entries: readonly ChatHistoryEntry[],
  nowMs: number,
  locale?: string,
): HistoryGroup[] {
  const groups: HistoryGroup[] = [];
  const pinned = entries.filter((e) => e.pinned);
  if (pinned.length > 0) groups.push({ label: "Pinned", entries: pinned });
  const rest = entries
    .filter((e) => !e.pinned)
    .sort((a, b) => b.saved_ms - a.saved_ms);
  for (const entry of rest) {
    const label = groupLabel(entry.saved_ms, nowMs, locale);
    const last = groups.at(-1);
    if (last?.label === label) last.entries.push(entry);
    else groups.push({ label, entries: [entry] });
  }
  return groups;
}

/** Sessions whose title or folder contains every word of `query` (any case). */
export function filterHistory(
  entries: readonly ChatHistoryEntry[],
  query: string,
): ChatHistoryEntry[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [...entries];
  return entries.filter((e) => {
    const hay = `${e.title} ${e.project}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

/** The last part of a folder path: "jev-switch" for "/Users/me/src/jev-switch". */
export function folderName(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.at(-1) ?? path;
}
