import { describe, expect, it } from "vitest";
import type { ChatToolCall } from "../ipc/chat-bindings/ChatToolCall";
import { turnFixtures } from "../ipc/chat-fixtures";
import {
  FIT_CLOSER,
  MAX_PHASE_RUNS,
  MAX_ZOOM,
  MIN_ZOOM,
  PLATE_H,
  PLATE_W,
  breakdown,
  cardOf,
  cardSpot,
  constellationLines,
  linkPoint,
  dust,
  fitMarks,
  fitView,
  fromScreen,
  clusters,
  linkOpacity,
  neighbours,
  hitTest,
  labelSpot,
  layoutMarks,
  markExtent,
  markPath,
  markScale,
  panBy,
  phaseLabels,
  phasesOf,
  rotateAt,
  runsOf,
  stepKind,
  stepsOf,
  summaryOf,
  toScreen,
  zoomAt,
  type Drawn,
  type Mode,
  type Placed,
  type ViewState,
} from "./starmap";

const t = (
  summary: string,
  ok: boolean | null = true,
  edit: ChatToolCall["edit"] = null,
  output: string | null = null,
): ChatToolCall => ({ summary, ok, output_preview: output, edit });

const big = stepsOf(turnFixtures.bigturn(), true);
const agent = stepsOf(turnFixtures.agentturn(), true);

/** Marks as they draw in a canvas of the reference size at zoom 1. */
function drawnAt(marks: readonly Placed[], mode: Mode): Drawn[] {
  const view =
    mode === "rail" ? fitView(mode, 280, 170) : fitView(mode, 720, 480);
  return marks.map((m) => ({ mark: m, at: toScreen(m, view), ext: m.ext }));
}

describe("steps and families", () => {
  it("sorts every kind of call into look, write and act", () => {
    const kinds = [
      t("Read a.ts"),
      t("Grep x"),
      t("Bash rg -n x src/"),
      t("WebFetch https://x"),
      t("Edit a.ts", true, { path: "a.ts", removed: ["a"], added: ["b"] }),
      t("Write b.ts", true, { path: "b.ts", removed: [], added: ["b"] }),
      t("Bash pnpm test"),
      t("TodoWrite"),
      t("mcp__jev__delegate brief"),
      t("mcp__github__get_pr 1"),
    ].map(stepKind);
    expect(kinds).toEqual([
      "read",
      "search",
      "search",
      "web",
      "edit",
      "create",
      "command",
      "bookkeeping",
      "handoff",
      "other",
    ]);
  });

  it("lets only the latest call of a live turn run", () => {
    const steps = stepsOf(
      [t("Bash pnpm a", null), t("Bash pnpm b", null), t("Grep x", null)],
      true,
    );
    expect(steps.map((s) => s.state)).toEqual(["plain", "plain", "running"]);
    expect(
      stepsOf([t("Grep x", null)], false).map((s) => s.state),
    ).not.toContain("running");
  });
});

describe("phases and runs", () => {
  it("closes a phase at each task-list update", () => {
    const phases = phasesOf(big);
    expect(phases.map((p) => p.steps.length)).toEqual([
      14, 12, 6, 12, 14, 10, 13,
    ]);
    for (const p of phases.slice(0, -1))
      expect(p.steps.at(-1)?.kind).toBe("bookkeeping");
    expect(phases.flatMap((p) => p.steps)).toEqual(big);
  });

  it("joins a leading task-list update to the phase it opens", () => {
    const steps = stepsOf(
      [t("TodoWrite"), t("Read a.ts"), t("TodoWrite"), t("Read b.ts")],
      false,
    );
    expect(phasesOf(steps).map((p) => p.steps.length)).toEqual([3, 1]);
  });

  it("names a phase for what it did most, and an editing phase for its biggest change", () => {
    expect(phasesOf(big).map((p) => p.name)).toEqual([
      "Reading store.ts",
      "Reading +page.svelte",
      "Reading settings.ts",
      "Editing index.ts",
      "Reading settings.store.test.ts",
      "Running pnpm test",
      "Reading providers.ts",
    ]);
  });

  it("splits a long phase with no task list into short constellations", () => {
    const tools = [...Array(60).keys()].map((i) =>
      i % 2 === 0
        ? t(`Read f${String(i)}.ts`)
        : t(`Edit f${String(i)}.ts`, true, {
            path: `f${String(i)}.ts`,
            removed: ["a"],
            added: ["b"],
          }),
    );
    const phases = phasesOf(stepsOf(tools, false));
    expect(phases.length).toBeGreaterThan(1);
    const runs = runsOf(phases);
    for (const p of phases)
      expect(
        runs.filter((r) => r.phase === p.index).length,
      ).toBeLessThanOrEqual(MAX_PHASE_RUNS);
  });

  it("merges consecutive same-family steps; failed and running stand alone", () => {
    const steps = stepsOf(
      [
        t("Read a.ts"),
        t("Grep x"),
        t("Read b.ts"),
        t("Edit a.ts", true, { path: "a.ts", removed: [], added: ["x"] }),
        t("Bash pnpm test", false, null, "Exit code 1"),
        t("Bash pnpm test"),
        t("Bash pnpm check"),
        t("Grep y", null),
      ],
      true,
    );
    const runs = runsOf(phasesOf(steps));
    expect(runs.map((r) => [r.kind, r.steps.length])).toEqual([
      ["look", 3],
      ["write", 1],
      ["failed", 1],
      ["act", 2],
      ["running", 1],
    ]);
  });

  it("draws the design's reference turn as the same 32 marks in both views", () => {
    const expanded = layoutMarks(big, "expanded").marks;
    const rail = layoutMarks(big, "rail").marks;
    expect(expanded).toHaveLength(32);
    expect(rail).toHaveLength(32);
    // Every step is in exactly one mark, in both views.
    for (const marks of [expanded, rail])
      expect(
        marks.flatMap((m) => m.steps.map((s) => s.index)).sort((a, b) => a - b),
      ).toEqual(big.map((s) => s.index));
    expect(rail.map((m) => m.kind)).toEqual(expanded.map((m) => m.kind));
    rail.forEach((m, i) => {
      expect(m.r).toBeLessThan(expanded[i]?.r ?? 0);
    });
  });
});

describe("layout", () => {
  for (const turn of [
    { name: "bigturn", steps: big },
    { name: "agentturn", steps: agent },
  ])
    for (const mode of ["rail", "expanded"] as const) {
      it(`${turn.name} ${mode}: deterministic, inside the plate, nothing overlaps`, () => {
        const a = layoutMarks(turn.steps, mode).marks;
        expect(layoutMarks(turn.steps, mode).marks).toEqual(a);
        const drawn = drawnAt(a, mode);
        for (const d of drawn) {
          expect(d.mark.x).toBeGreaterThan(0);
          expect(d.mark.x).toBeLessThan(PLATE_W);
          expect(d.mark.y).toBeGreaterThan(0);
          expect(d.mark.y).toBeLessThan(PLATE_H);
        }
        for (let i = 0; i < drawn.length; i++)
          for (let j = i + 1; j < drawn.length; j++) {
            const p = drawn[i];
            const q = drawn[j];
            if (!p || !q) continue;
            const gap =
              Math.hypot(p.at.x - q.at.x, p.at.y - q.at.y) - p.ext - q.ext;
            expect(gap, `${String(i)}–${String(j)}`).toBeGreaterThan(0);
          }
      });
    }

  it("runs time left to right: each phase sits right of the one before", () => {
    const laid = layoutMarks(big, "expanded");
    const marks = laid.marks;
    const phases = laid.phases;
    const mid = phases.map((p) => {
      const mine = marks.filter((m) => m.phase === p.index);
      return mine.reduce((a, m) => a + m.x, 0) / mine.length;
    });
    for (let i = 1; i < mid.length; i++)
      expect(mid[i]).toBeGreaterThan(mid[i - 1] ?? 0);
  });

  it("sizes a mark by its step count", () => {
    const marks = layoutMarks(big, "expanded").marks;
    const look = marks.filter((m) => m.kind === "look");
    const one = look.find((m) => m.steps.length === 1);
    const many = look.reduce((a, m) =>
      m.steps.length > a.steps.length ? m : a,
    );
    expect(one?.r).toBeCloseTo(3.6);
    expect(many.r).toBeCloseTo(3.6 + 1.7 * Math.sqrt(many.steps.length - 1));
    expect(marks.find((m) => m.kind === "failed")?.r).toBe(6.2);
    expect(marks.find((m) => m.kind === "running")?.r).toBe(4);
  });

  it("draws circles, rounded squares and triangles, never spikes", () => {
    expect(markPath("look", 4)).toMatch(/a/);
    expect(markPath("write", 4)).toMatch(/Q/);
    expect(markPath("act", 4).match(/L/g)).toHaveLength(2);
    expect(markExtent("act", 4)).toBeCloseTo(5.4);
  });

  it("links each mark to the next in time, clear of every mark", () => {
    const marks = layoutMarks(big, "expanded").marks;
    const drawn = drawnAt(marks, "expanded");
    const lines = constellationLines(drawn);
    // One link per pair of marks next to each other in time, across phases too.
    expect(lines.length).toBeGreaterThan(drawn.length * 0.8);
    expect(lines.length).toBeLessThan(drawn.length);
    expect(lines.some((l) => l.cross)).toBe(true);
    for (const l of lines) {
      expect(l.to).toBe(l.from + 1);
      for (const d of drawn)
        for (let s = 0; s <= 20; s++) {
          const p = linkPoint(l, s / 20);
          expect(Math.hypot(d.at.x - p.x, d.at.y - p.y)).toBeGreaterThan(d.ext);
        }
    }
  });

  it("fades older links, so the turn reads left to right", () => {
    const lines = constellationLines(
      drawnAt(layoutMarks(big, "expanded").marks, "expanded"),
    );
    const first = lines[0];
    const last = lines[lines.length - 1];
    if (!first || !last) throw new Error("links");
    expect(first.age).toBe(0);
    expect(last.age).toBe(1);
    expect(linkOpacity(last, "expanded")).toBeGreaterThan(
      linkOpacity(first, "expanded"),
    );
    expect(linkOpacity(last, "rail")).toBeGreaterThan(
      linkOpacity(last, "expanded"),
    );
  });

  it("lights a mark and the ones either side of it in time on hover", () => {
    expect([...neighbours(4)].sort()).toEqual([3, 4, 5]);
  });

  it("gathers dust round every mark, more for more steps, the same every time", () => {
    const drawn = drawnAt(layoutMarks(big, "expanded").marks, "expanded");
    const specks = clusters(drawn);
    expect(clusters(drawn)).toEqual(specks);
    const count = (i: number) => specks.filter((c) => c.mark === i).length;
    for (const d of drawn) {
      expect(count(d.mark.index)).toBeGreaterThan(0);
      for (const c of specks.filter((s) => s.mark === d.mark.index))
        expect(Math.hypot(c.dx, c.dy)).toBeGreaterThanOrEqual(1.5);
    }
    const byLength = [...drawn].sort(
      (a, b) => a.mark.steps.length - b.mark.steps.length,
    );
    const few = byLength[0];
    const many = byLength[byLength.length - 1];
    if (!few || !many) throw new Error("marks");
    expect(count(many.mark.index)).toBeGreaterThanOrEqual(
      count(few.mark.index),
    );
  });

  it("puts a phase name clear of every mark and of the card", () => {
    const drawn = drawnAt(layoutMarks(big, "expanded").marks, "expanded");
    const name = "Editing index.ts";
    const free = labelSpot(name, 3, drawn, 720, 480);
    if (!free) throw new Error("a spot");
    for (const d of drawn)
      expect(Math.hypot(d.at.x - free.x, d.at.y - free.y)).toBeGreaterThan(
        d.ext + 4,
      );
    const card = {
      x0: free.x - 150,
      y0: free.y - 20,
      x1: free.x + 150,
      y1: free.y + 20,
    };
    const moved = labelSpot(name, 3, drawn, 720, 480, [card]);
    if (moved) {
      const inside =
        moved.x > card.x0 - 60 &&
        moved.x < card.x1 + 60 &&
        moved.y > card.y0 - 7 &&
        moved.y < card.y1 + 7;
      expect(inside).toBe(false);
    }
  });

  it("finds the mark under the pointer within 12 px of its edge", () => {
    const drawn = drawnAt(layoutMarks(big, "expanded").marks, "expanded");
    const d = drawn[5];
    if (!d) throw new Error("a mark");
    expect(hitTest(drawn, d.at)).toBe(d.mark.index);
    expect(hitTest(drawn, { x: d.at.x + d.ext + 11, y: d.at.y })).toBe(
      d.mark.index,
    );
    expect(hitTest(drawn, { x: 1, y: 1 })).toBeNull();
  });
});

describe("card placement", () => {
  it("goes right of the mark, else left, else below or above it", () => {
    expect(cardSpot({ x: 100, y: 200 }, 5, 220, 90, 720, 480)).toEqual({
      x: 119,
      y: 155,
    });
    expect(cardSpot({ x: 600, y: 200 }, 5, 220, 90, 720, 480)).toEqual({
      x: 361,
      y: 155,
    });
    // A narrow rail: below a mark in the upper half, above one in the lower half.
    expect(cardSpot({ x: 140, y: 60 }, 4, 220, 90, 280, 170)).toEqual({
      x: 30,
      y: 74,
    });
    expect(cardSpot({ x: 140, y: 120 }, 4, 220, 90, 280, 170)).toEqual({
      x: 30,
      y: 16,
    });
  });
});

describe("words", () => {
  it("cards say count, kinds, lines and phase", () => {
    const laid = layoutMarks(big, "expanded");
    const marks = laid.marks;
    const phases = laid.phases;
    const write = marks.find((m) => m.kind === "write" && m.steps.length === 5);
    if (!write) throw new Error("a write run");
    const card = cardOf(write, phases, big.length);
    expect(card.title).toBe("Write · 5 steps");
    expect(card.range).toBe("33–37 / 81");
    expect(card.meta).toBe("4 edits · 1 new file");
    expect(card.added).toBe(184);
    expect(card.removed).toBe(96);
    expect(card.phase).toBe(phases[write.phase]?.name);
  });

  it("a failed command's card says its exit and why", () => {
    const laid = layoutMarks(big, "expanded");
    const marks = laid.marks;
    const phases = laid.phases;
    const failed = marks.find((m) => m.kind === "failed");
    if (!failed) throw new Error("a failure");
    const card = cardOf(failed, phases, big.length);
    expect(card.title).toBe("Command failed");
    expect(card.meta).toBe("exit 1 · 1 failing: migrate v2→v3");
  });

  it("orders a breakdown by count", () => {
    const steps = stepsOf(
      [t("Read a"), t("Grep x"), t("Grep y"), t("WebFetch https://z")],
      false,
    );
    expect(breakdown(steps)).toBe("2 searches · 1 read · 1 web fetch");
  });

  it("sums the turn up", () => {
    expect(summaryOf(big, phasesOf(big))).toBe(
      "This turn: 81 steps in 7 phases, now searching settings in CHANGELOG.md, 1 failed command",
    );
  });
});

describe("view maths", () => {
  const v: ViewState = { zoom: 1.5, x: 40, y: -10, angle: 0.4 };
  const fit = 1;

  it("maps screen and plate points both ways", () => {
    const p = { x: 12, y: -7 };
    const back = fromScreen(toScreen(p, v), v);
    expect(back.x).toBeCloseTo(p.x);
    expect(back.y).toBeCloseTo(p.y);
  });

  it("zooms about the pointer and stays within its limits", () => {
    const at = { x: 100, y: 60 };
    const under = fromScreen(at, v);
    const zoomed = zoomAt(v, 2, at, fit);
    expect(zoomed.zoom).toBeCloseTo(3);
    const still = toScreen(under, zoomed);
    expect(still.x).toBeCloseTo(at.x);
    expect(still.y).toBeCloseTo(at.y);
    expect(zoomAt(v, 1000, at, fit).zoom).toBe(MAX_ZOOM);
    expect(zoomAt(v, 0.0001, at, fit).zoom).toBe(MIN_ZOOM);
  });

  it("rotates about a fixed screen point", () => {
    const at = { x: 50, y: 50 };
    const under = fromScreen(at, v);
    const turned = rotateAt(v, Math.PI / 3, at);
    expect(turned.angle).toBeCloseTo(v.angle + Math.PI / 3);
    const still = toScreen(under, turned);
    expect(still.x).toBeCloseTo(at.x);
    expect(still.y).toBeCloseTo(at.y);
  });

  it("pans by a screen offset", () => {
    const p = { x: 3, y: 4 };
    const a = toScreen(p, v);
    const b = toScreen(p, panBy(v, 10, -5));
    expect(b.x - a.x).toBeCloseTo(10);
    expect(b.y - a.y).toBeCloseTo(-5);
  });

  it("fits and centres the plate: 1:1 expanded, 0.333 in the rail", () => {
    expect(fitView("expanded", 720, 480)).toEqual({
      zoom: 1,
      x: 0,
      y: 0,
      angle: 0,
    });
    const rail = fitView("rail", 280, 170);
    expect(rail.zoom).toBeCloseTo(0.333, 3);
    const c = toScreen({ x: PLATE_W / 2, y: PLATE_H / 2 }, rail);
    expect(c.x).toBeCloseTo(140);
    expect(c.y).toBeCloseTo(85);
  });

  it("marks shrink with the plate but grow slower than its spacing", () => {
    expect(markScale(1)).toBe(1);
    expect(markScale(0.5)).toBe(0.5);
    expect(markScale(4)).toBe(2);
    expect(markScale(2)).toBeLessThan(2);
  });
});

describe("finished plate", () => {
  const steps = stepsOf([t("Read a.ts"), t("Read b.ts"), t("Read c.ts")], true);
  const layout = layoutMarks(steps, "rail");

  it("fits a few marks closer than the whole plate, never past FIT_CLOSER", () => {
    const whole = fitView("rail", 280, 170);
    const near = fitMarks("rail", 280, 170, layout.marks);
    expect(near.zoom).toBeGreaterThanOrEqual(whole.zoom);
    expect(near.zoom).toBeLessThanOrEqual(whole.zoom * FIT_CLOSER + 1e-9);
    expect(fitMarks("rail", 280, 170, [])).toEqual(whole);
  });

  it("names each phase once, with its step count, cut to fit", () => {
    const wide = layoutMarks(big, "expanded");
    const names = phaseLabels(
      wide.phases,
      drawnAt(wide.marks, "expanded"),
      720,
      480,
      6,
    );
    expect(names.length).toBeGreaterThan(0);
    expect(new Set(names.map((n) => n.phase)).size).toBe(names.length);
    for (const n of names) expect(n.name.length).toBeLessThanOrEqual(6);
    const first = names[0];
    expect(first?.count).toBe(wide.phases[first?.phase ?? 0]?.steps.length);
  });

  it("scatters the same dust every time, inside the plate", () => {
    const a = dust(280, 170);
    expect(a).toEqual(dust(280, 170));
    for (const p of a) {
      expect(p.x).toBeLessThanOrEqual(280);
      expect(p.y).toBeLessThanOrEqual(170);
    }
  });
});
