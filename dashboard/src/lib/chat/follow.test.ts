import { describe, expect, it } from "vitest";
import { NEAR_BOTTOM_PX, keyScrollsUp, nearBottom } from "./follow";

describe("nearBottom", () => {
  it("counts the end, and a little above it, as the latest output", () => {
    expect(nearBottom(2000, 1400, 600)).toBe(true);
    expect(nearBottom(2000, 1400 - NEAR_BOTTOM_PX, 600)).toBe(true);
    expect(nearBottom(2000, 1400 - NEAR_BOTTOM_PX - 1, 600)).toBe(false);
  });

  it("is at the latest output when nothing scrolls", () => {
    expect(nearBottom(400, 0, 600)).toBe(true);
  });
});

describe("keyScrollsUp", () => {
  it("knows the keys that read back up the conversation", () => {
    for (const key of ["ArrowUp", "PageUp", "Home"]) {
      expect(keyScrollsUp(key, false)).toBe(true);
    }
    expect(keyScrollsUp(" ", true)).toBe(true);
    expect(keyScrollsUp(" ", false)).toBe(false);
    expect(keyScrollsUp("ArrowDown", false)).toBe(false);
    expect(keyScrollsUp("End", false)).toBe(false);
  });
});
