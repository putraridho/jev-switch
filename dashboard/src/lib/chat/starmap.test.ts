import { describe, expect, it } from "vitest";
import type { ChatToolCall } from "../ipc/chat-bindings/ChatToolCall";
import {
  GAP,
  fitView,
  fromScreen,
  layoutStars,
  rotateAt,
  starKind,
  starShape,
  starWords,
  starsOf,
  toScreen,
  zoomAt,
  MAX_ZOOM,
  MIN_ZOOM,
  type Star,
  type ViewState,
} from "./starmap";

const t = (
  summary: string,
  ok: boolean | null = true,
  edit: ChatToolCall["edit"] = null,
): ChatToolCall => ({ summary, ok, output_preview: null, edit });

describe("star layout", () => {
  it("is the same for the same seed and differs between turns", () => {
    expect(layoutStars(40, "turn-a")).toEqual(layoutStars(40, "turn-a"));
    expect(layoutStars(40, "turn-a")).not.toEqual(layoutStars(40, "turn-b"));
  });

  it("never moves a star already placed as the turn grows", () => {
    const small = layoutStars(30, "s");
    const big = layoutStars(90, "s");
    expect(big.slice(0, 30)).toEqual(small);
  });

  it("keeps every two stars at least GAP apart, even at 240 stars", () => {
    const points = layoutStars(240, "big");
    for (let i = 0; i < points.length; i++)
      for (let j = i + 1; j < points.length; j++) {
        const a = points[i];
        const b = points[j];
        if (!a || !b) continue;
        expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeGreaterThanOrEqual(
          GAP - 1e-9,
        );
      }
  });

  it("is a cluster, not a line: the field is far smaller than the path", () => {
    const points = layoutStars(80, "shape");
    const xs = points.map((p) => p.x);
    const ys = points.map((p) => p.y);
    const span = Math.max(
      Math.max(...xs) - Math.min(...xs),
      Math.max(...ys) - Math.min(...ys),
    );
    let path = 0;
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1];
      const b = points[i];
      if (a && b) path += Math.hypot(a.x - b.x, a.y - b.y);
    }
    expect(span).toBeLessThan(path / 5);
  });
});

describe("view maths", () => {
  const v: ViewState = { zoom: 1.5, x: 40, y: -10, angle: 0.4 };

  it("maps screen and layout points both ways", () => {
    const p = { x: 12, y: -7 };
    const back = fromScreen(toScreen(p, v), v);
    expect(back.x).toBeCloseTo(p.x);
    expect(back.y).toBeCloseTo(p.y);
  });

  it("zooms about the pointer and stays within its limits", () => {
    const at = { x: 100, y: 60 };
    const under = fromScreen(at, v);
    const zoomed = zoomAt(v, 2, at);
    expect(zoomed.zoom).toBeCloseTo(3);
    const still = toScreen(under, zoomed);
    expect(still.x).toBeCloseTo(at.x);
    expect(still.y).toBeCloseTo(at.y);
    expect(zoomAt(v, 1000, at).zoom).toBe(MAX_ZOOM);
    expect(zoomAt(v, 0.0001, at).zoom).toBe(MIN_ZOOM);
  });

  it("turns about a fixed screen point", () => {
    const at = { x: 50, y: 50 };
    const under = fromScreen(at, v);
    const turned = rotateAt(v, Math.PI / 3, at);
    expect(turned.angle).toBeCloseTo(v.angle + Math.PI / 3);
    const still = toScreen(under, turned);
    expect(still.x).toBeCloseTo(at.x);
    expect(still.y).toBeCloseTo(at.y);
  });

  it("fits every star inside the panel", () => {
    const points = layoutStars(60, "fit");
    const fitted = fitView(points, 300, 170);
    for (const p of points) {
      const s = toScreen(p, fitted);
      expect(s.x).toBeGreaterThanOrEqual(0);
      expect(s.x).toBeLessThanOrEqual(300);
      expect(s.y).toBeGreaterThanOrEqual(0);
      expect(s.y).toBeLessThanOrEqual(170);
    }
  });
});

describe("stars", () => {
  it("gives every kind of step its own star and shape", () => {
    const kinds = [
      t("Read a.ts"),
      t("Grep x"),
      t("WebFetch https://x"),
      t("Edit a.ts", true, { path: "a.ts", removed: ["a"], added: ["b"] }),
      t("Write b.ts", true, { path: "b.ts", removed: [], added: ["b"] }),
      t("Bash pnpm test"),
      t("TodoWrite"),
      t("mcp__jev__delegate brief"),
      t("mcp__github__get_pr 1"),
    ].map(starKind);
    expect(kinds).toEqual([
      "read",
      "search",
      "web",
      "edit",
      "create",
      "command",
      "bookkeeping",
      "handoff",
      "other",
    ]);
    const shapes = new Set(
      (
        [
          "read",
          "search",
          "web",
          "edit",
          "create",
          "command",
          "handoff",
          "other",
          "failed",
        ] as const
      ).map((k) => starShape(k, 5)),
    );
    expect(shapes.size).toBe(9);
  });

  it("says a step in words, without empty line counts", () => {
    const stars: Star[] = starsOf(
      [
        t("Read src/a.ts"),
        t("Edit src/b.ts", true, {
          path: "src/b.ts",
          removed: ["x"],
          added: ["y", "z"],
        }),
        t("Bash pnpm test", null),
      ],
      true,
    );
    const read: Star | undefined = stars[0];
    const edit: Star | undefined = stars[1];
    const cmd: Star | undefined = stars[2];
    if (!read || !edit || !cmd) throw new Error("three stars");
    expect(starWords(read, 3)).toBe("Step 1 of 3: Read src/a.ts");
    expect(starWords(edit, 3)).toBe(
      "Step 2 of 3: Edit src/b.ts, 2 lines added, 1 removed",
    );
    expect(starWords(cmd, 3)).toBe("Step 3 of 3: Ran pnpm test, running");
    expect(edit.weight).toBeGreaterThan(0);
    expect(read.weight).toBe(0);
  });
});
