import { describe, expect, it } from "vitest";
import { fixtures, fixtureNames } from "./ipc/fixtures";
import type { ProviderView } from "./ipc/bindings/ProviderView";
import type { Snapshot } from "./ipc/bindings/Snapshot";
import {
  allOffline,
  arrange,
  isEmpty,
  placeFor,
  placeholderWindows,
} from "./overview";

const keys = (list: readonly ProviderView[]) => list.map((p) => p.provider);

describe("overview arrangement", () => {
  it("puts Claude and Codex at the top and the rest under Other providers", () => {
    const arranged = arrange(fixtures.known.snapshot);
    expect(keys(arranged.meters)).toEqual(["claude", "codex"]);
    expect(keys(arranged.others)).toEqual(["deepseek"]);
    expect(keys(arranged.unsupported)).toEqual(["antigravity", "grok"]);
  });

  it("keeps every provider in its place in every state", () => {
    for (const name of fixtureNames) {
      const arranged = arrange(fixtures[name].snapshot);
      expect(keys(arranged.meters), name).toEqual(["claude", "codex"]);
    }
  });

  it("keeps the fixed order even when a later provider is raised", () => {
    const base = fixtures.critical.snapshot;
    const reversed: Snapshot = {
      ...base,
      providers: [...base.providers].reverse(),
    };
    expect(keys(arrange(reversed).meters)).toEqual(["claude", "codex"]);
  });

  it("gives an unavailable Antigravity its own row, not the no-source block", () => {
    const arranged = arrange(fixtures.full.snapshot);
    expect(keys(arranged.others)).toEqual(["deepseek", "antigravity"]);
    expect(keys(arranged.unsupported)).toEqual(["grok"]);
  });

  it("leaves hidden providers out", () => {
    const hidden: Snapshot = {
      ...fixtures.known.snapshot,
      providers: fixtures.known.snapshot.providers.map((p) =>
        p.provider === "claude" ? { ...p, enabled: false } : p,
      ),
    };
    expect(keys(arrange(hidden).meters)).toEqual(["codex"]);
    expect(
      isEmpty(
        arrange({
          ...hidden,
          providers: hidden.providers.map((p) => ({ ...p, enabled: false })),
        }),
      ),
    ).toBe(true);
    expect(isEmpty(arrange(hidden))).toBe(false);
  });

  it("draws two empty windows for a plan provider with no reading", () => {
    expect(placeholderWindows("claude").map((w) => w.kind)).toEqual([
      "five_hour",
      "seven_day",
    ]);
    expect(placeholderWindows("deepseek")).toEqual([]);
    expect(placeFor("antigravity")).toBe("others");
  });
});

describe("allOffline", () => {
  it("is true only when every source Flashboard reads fails offline", () => {
    expect(allOffline(fixtures.offline.snapshot)).toBe(true);
    expect(allOffline(fixtures.unavailable.snapshot)).toBe(false);
    expect(allOffline(fixtures.known.snapshot)).toBe(false);
    expect(allOffline(null)).toBe(false);
  });
});
