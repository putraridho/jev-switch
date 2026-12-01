import { describe, expect, it } from "vitest";
import {
  latestThought,
  splitThoughts,
  thoughtsLabel,
  workedFor,
} from "./thoughts";

describe("thoughts and the closing row", () => {
  it("folds reasoning into thoughts, one per paragraph", () => {
    expect(splitThoughts("a\n\nb\n  \n\nc")).toEqual(["a", "b", "c"]);
    expect(splitThoughts(null)).toEqual([]);
    expect(splitThoughts("   ")).toEqual([]);
    expect(latestThought("first\n\nsecond\nline")).toBe("second line");
    expect(latestThought(undefined)).toBe("");
  });

  it("counts thoughts and says how long a turn worked", () => {
    expect(thoughtsLabel(1)).toBe("1 thought");
    expect(thoughtsLabel(8)).toBe("8 thoughts");
    expect(workedFor(42_000)).toBe("42s");
    expect(workedFor(184_000)).toBe("3m 04s");
    expect(workedFor(3_720_000)).toBe("1h 02m");
    expect(workedFor(-5)).toBe("0s");
  });
});
