import { describe, expect, it } from "vitest";
import { markSpoken, normalizeTag } from "./marks";

describe("session marks", () => {
  it("keeps a tag as one lowercase word", () => {
    expect(normalizeTag("  #UI Polish ")).toBe("ui-polish");
    expect(normalizeTag("###")).toBeNull();
    expect(normalizeTag("x".repeat(40))).toHaveLength(32);
  });

  it("says what changed", () => {
    expect(markSpoken({ kind: "pin", on: true })).toBe("Pinned");
    expect(markSpoken({ kind: "pin", on: false })).toBe("Unpinned");
    expect(markSpoken({ kind: "archive", on: true })).toBe("Archived");
    expect(markSpoken({ kind: "archive", on: false })).toBe("Unarchived");
    expect(markSpoken({ kind: "tag", tag: "ui" })).toBe("Tagged ui");
    expect(markSpoken({ kind: "untag", tag: "ui" })).toBe("Removed tag ui");
  });
});
