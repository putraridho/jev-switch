import { describe, expect, it } from "vitest";
import { NEAR_BOTTOM_PX, nearBottom } from "./follow";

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
