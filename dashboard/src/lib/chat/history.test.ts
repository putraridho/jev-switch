import { describe, expect, it } from "vitest";
import type { ChatHistoryEntry } from "../ipc/chat-bindings/ChatHistoryEntry";
import { filterHistory, folderName, groupHistory, groupLabel } from "./history";

const NOW = new Date(2026, 10, 29, 14, 30).getTime();
const DAY = 86_400_000;

function entry(
  title: string,
  savedMs: number,
  over: Partial<ChatHistoryEntry> = {},
): ChatHistoryEntry {
  return {
    path: `/state/sessions/x/${title}.json`,
    project: "/Users/me/src/jev-switch",
    title,
    saved_ms: savedMs,
    turns: 2,
    providers: ["claude"],
    pinned: false,
    tags: [],
    archived: false,
    current: false,
    ...over,
  };
}

describe("history", () => {
  it("labels by day, week, month and year", () => {
    expect(groupLabel(NOW - 60_000, NOW, "en-US")).toBe("Today");
    expect(groupLabel(NOW - DAY, NOW, "en-US")).toBe("Yesterday");
    expect(groupLabel(NOW - 4 * DAY, NOW, "en-US")).toBe("Previous 7 days");
    expect(groupLabel(NOW - 20 * DAY, NOW, "en-US")).toBe("Previous 30 days");
    expect(groupLabel(new Date(2026, 5, 3).getTime(), NOW, "en-US")).toBe(
      "June",
    );
    expect(groupLabel(new Date(2025, 11, 3).getTime(), NOW, "en-US")).toBe(
      "December 2025",
    );
  });

  it("groups newest first with pinned sessions on top", () => {
    const groups = groupHistory(
      [
        entry("old", NOW - 3 * DAY),
        entry("now", NOW - 1000),
        entry("pinned", NOW - 40 * DAY, { pinned: true }),
        entry("earlier today", NOW - 3_600_000),
      ],
      NOW,
      "en-US",
    );
    expect(groups.map((g) => g.label)).toEqual([
      "Pinned",
      "Today",
      "Previous 7 days",
    ]);
    expect(groups[1]?.entries.map((e) => e.title)).toEqual([
      "now",
      "earlier today",
    ]);
  });

  it("filters by title and folder words", () => {
    const list = [
      entry("Fix flaky watch test", NOW),
      entry("Explain the crate", NOW, { project: "/src/usage-io" }),
    ];
    expect(filterHistory(list, "flaky").map((e) => e.title)).toEqual([
      "Fix flaky watch test",
    ]);
    expect(filterHistory(list, "usage explain")).toHaveLength(1);
    expect(filterHistory(list, "  ")).toHaveLength(2);
  });

  it("names the folder", () => {
    expect(folderName("/Users/me/src/jev-switch")).toBe("jev-switch");
    expect(folderName("C:\\src\\app\\")).toBe("app");
  });
});
