import { describe, expect, it } from "vitest";
import { allowedCall, allowedLine, sortNotes } from "./notes";

describe("turn notes", () => {
  it("folds the auto-allowed calls apart from every other note", () => {
    const sorted = sortNotes([
      "✓ auto-allowed cargo clippy --all-targets",
      "Codex hit its limit; trying Claude",
      "✓ allowed (remembered) pnpm test",
      "✓ auto-allowed rg -n x src/",
    ]);
    expect(sorted.allowed).toEqual([
      "cargo clippy --all-targets",
      "pnpm test",
      "rg -n x src/",
    ]);
    expect(sorted.other).toEqual(["Codex hit its limit; trying Claude"]);
    expect(allowedCall("✓ done")).toBeNull();
    expect(allowedLine(1)).toBe("1 command auto-allowed");
    expect(allowedLine(7)).toBe("7 commands auto-allowed");
  });
});
