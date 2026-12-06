import { describe, expect, it } from "vitest";
import { fixtures } from "../ipc/fixtures";
import type { ChatMessage } from "../ipc/chat-bindings/ChatMessage";
import type { ChatProviderStatus } from "../ipc/chat-bindings/ChatProviderStatus";
import {
  backdrop,
  backdropView,
  busiestBp,
  isDark,
  presence,
  seeds,
  warmth,
} from "./backdrop";
import {
  YOU,
  arcLift,
  arcPoint,
  constellation,
  orbRadius,
  recentRoutes,
  ring,
  routeCounts,
  routingSummary,
  stars,
  type Star,
} from "./constellation";
import {
  SOFT_STRIDE,
  billboard,
  ribbon,
  sphereMesh,
  type Pass,
  type Picture,
} from "./geometry";
import {
  PITCH,
  easeOut,
  orbitView,
  spring,
  parseColor,
  project,
  turn,
  type Vec3,
} from "./math";
import { SETTLED, placeTags, spreadLabels } from "./night";
import { moonAt, orchestra, orchestraSummary, workers } from "./orchestra";
import { stepAt, stepPath, trackAt } from "./steppath";
import type { StepRow } from "../chat/steps";
import type { Palette } from "./palette";

const palette: Palette = {
  paper: [1, 1, 1],
  ink: [0, 0, 0],
  muted: [0.4, 0.4, 0.4],
  faint: [0.5, 0.5, 0.5],
  rule: [0.9, 0.9, 0.9],
  alert: [1, 0, 0],
  desk: [0.05, 0.05, 0.05],
  added: [0, 0.6, 0],
};

const view = orbitView({ yaw: 0.4, pitch: 0.5, distance: 25 }, 1.2);
const settled = { intro: SETTLED, pulse: 0.5, breath: 0.5 };

/** The orbs a picture draws (after you, the first). */
const orbsOf = (picture: Picture) =>
  picture.passes.flatMap((p: Pass) => (p.kind === "orbs" ? p.orbs : []));
/** Soft vertices a picture draws. */
const softVertices = (picture: Picture): number =>
  picture.passes.reduce(
    (n, p) => n + (p.kind === "soft" ? p.data.length / SOFT_STRIDE : 0),
    0,
  );

const status = (
  provider: ChatProviderStatus["provider"],
  ready = true,
): ChatProviderStatus => ({ provider, ready, detail: "", plan: null });

const reply = (
  provider: ChatMessage["provider"],
  role: ChatMessage["role"] = "assistant",
): ChatMessage => ({
  id: 1,
  role,
  content: "",
  provider,
  model: null,
  route_reason: null,
  tool_calls: [],
  thinking: null,
  changed_files: [],
  status: "answered",
  usage: null,
  attachments: [],
});

const star = (over: Partial<Star> = {}): Star => ({
  provider: "claude",
  usedBp: 6200,
  ready: true,
  raised: false,
  ...over,
});

describe("3D math", () => {
  it("keeps the pitch between the floor and straight down", () => {
    const start = { yaw: 0, pitch: 0.7, distance: 24 };
    expect(turn(start, 0, 10).pitch).toBe(PITCH.max);
    expect(turn(start, 0, -10).pitch).toBe(PITCH.min);
    expect(turn(start, 1, 0).yaw).toBe(1);
  });

  it("projects the target to the middle of the canvas", () => {
    const camera = orbitView({ yaw: 0.4, pitch: 0.6, distance: 20 }, 2).matrix;
    const p = project(camera, [0, 0, 0], 400, 200);
    expect(p?.x).toBeCloseTo(200);
    expect(p?.y).toBeCloseTo(100);
  });

  it("leaves out a point behind the camera", () => {
    const camera = orbitView({ yaw: 0, pitch: 0.2, distance: 10 }, 1).matrix;
    expect(project(camera, [0, 0, 40], 100, 100)).toBeNull();
  });

  it("parses the colour forms a token resolves to", () => {
    expect(parseColor("#fff")).toEqual([1, 1, 1]);
    expect(parseColor(" #26262A ")?.map((c) => Math.round(c * 255))).toEqual([
      38, 38, 42,
    ]);
    expect(parseColor("#26262a3d")?.[2]).toBeCloseTo(42 / 255);
    expect(parseColor("rgb(255, 0, 51)")).toEqual([1, 0, 0.2]);
    expect(parseColor("oklch(0.5 0.1 20)")).toBeNull();
  });
});

describe("3D geometry", () => {
  it("builds a round unit sphere", () => {
    const mesh = sphereMesh();
    expect(mesh.length % 9).toBe(0);
    for (let i = 0; i < mesh.length; i += 3)
      expect(
        Math.hypot(mesh[i] ?? 0, mesh[i + 1] ?? 0, mesh[i + 2] ?? 0),
      ).toBeCloseTo(1);
  });

  it("faces a billboard to the camera and carries its colour", () => {
    const out: number[] = [];
    billboard(out, [0, 0, 0], 1, view, [1, 0.5, 0, 0.25]);
    expect(out.length / SOFT_STRIDE).toBe(6);
    expect(out.slice(5, 9)).toEqual([1, 0.5, 0, 0.25]);
  });

  it("builds a ribbon of two triangles per step, tapered as asked", () => {
    const out: number[] = [];
    const points: Vec3[] = [
      [0, 0, 0],
      [1, 0, 0],
      [2, 0, 0],
    ];
    ribbon(
      out,
      points,
      view,
      (u) => u,
      () => [0, 0, 0, 1],
    );
    expect(out.length / SOFT_STRIDE).toBe(12);
    // Zero width at the start: both edges meet on the curve.
    expect(out[0]).toBeCloseTo(0);
    expect(out[9]).toBeCloseTo(0);
  });

  it("eases an entrance and settles", () => {
    expect(easeOut(0)).toBe(0);
    expect(easeOut(1)).toBe(1);
    expect(spring(0)).toBe(0);
    expect(spring(2)).toBe(1);
    expect(Math.max(spring(0.3), spring(0.4), spring(0.5))).toBeGreaterThan(1);
  });
});

describe("routing constellation", () => {
  it("takes the providers Chat knows, in the fixed order", () => {
    const list = stars(
      [status("codex"), status("claude"), status("grok", false)],
      fixtures.known.snapshot,
    );
    expect(list.map((s) => s.provider)).toEqual(["claude", "codex", "grok"]);
    expect(list[0]?.usedBp).not.toBeNull();
    expect(list[2]?.ready).toBe(false);
  });

  it("raises a provider past the warning mark", () => {
    const list = stars(
      [status("claude"), status("codex")],
      fixtures.critical.snapshot,
    );
    expect(list.some((s) => s.raised)).toBe(true);
  });

  it("follows the last answered turns, oldest first", () => {
    const messages = [
      reply(null, "user"),
      reply("claude"),
      reply(null, "user"),
      reply("codex"),
      reply(null),
      reply("claude"),
    ];
    expect(recentRoutes(messages)).toEqual(["claude", "codex", "claude"]);
    expect(recentRoutes(messages, 2)).toEqual(["codex", "claude"]);
  });

  it("counts turns per provider, most first", () => {
    expect(routeCounts(["codex", "claude", "claude", "antigravity"])).toEqual([
      { provider: "claude", count: 2 },
      { provider: "codex", count: 1 },
      { provider: "antigravity", count: 1 },
    ]);
  });

  it("puts every provider on the ring at the same distance", () => {
    for (const p of ring(5, 8)) expect(Math.hypot(p[0], p[2])).toBeCloseTo(8);
  });

  it("grows an orb with plan use and arcs newer turns higher", () => {
    expect(orbRadius(9000)).toBeGreaterThan(orbRadius(1000));
    expect(orbRadius(null)).toBe(orbRadius(0));
    expect(arcLift(3)).toBeGreaterThan(arcLift(2));
  });

  it("starts an arc at you and ends it on the provider", () => {
    const to: Vec3 = [5, 2, -3];
    expect(arcPoint(to, 4, 0).map((c) => c + 0)).toEqual([0, YOU[1], 0]);
    expect(arcPoint(to, 4, 1)).toEqual(to);
    expect(arcPoint(to, 4, 0.5)[1]).toBeGreaterThan(to[1]);
  });

  it("draws a provider that isn't set up as glass, labelled under it", () => {
    const off = constellation(
      [star({ ready: false })],
      [],
      null,
      palette,
      view,
      settled,
    );
    const orb = orbsOf(off.picture)[1];
    expect(orb?.material.alpha).toBeLessThan(1);
    expect(off.tags[0]?.below).toBe(true);
    const on = constellation([star()], [], null, palette, view, settled);
    expect(orbsOf(on.picture)[1]?.material.alpha).toBe(1);
    expect(on.tags[0]?.below).toBe(false);
  });

  it("colours a raised provider with the alert colour", () => {
    const scene = constellation(
      [star({ raised: true })],
      [],
      null,
      palette,
      view,
      settled,
    );
    expect(orbsOf(scene.picture)[1]?.material.base).toEqual(palette.alert);
  });

  it("springs the orbs in from nothing", () => {
    const start = constellation([star()], [], null, palette, view, {
      ...settled,
      intro: 0,
    });
    expect(orbsOf(start.picture)[1]?.radius).toBe(0);
    const end = constellation([star()], [], null, palette, view, settled);
    expect(orbsOf(end.picture)[1]?.radius).toBeCloseTo(orbRadius(6200));
  });

  it("draws on the night panel's ground and adds a comet only while a turn runs", () => {
    const list = [star(), star({ provider: "codex" })];
    const idle = constellation(
      list,
      ["claude", "codex"],
      null,
      palette,
      view,
      settled,
    );
    expect(idle.picture.ground).toEqual(palette.desk);
    const live = constellation(
      list,
      ["claude", "codex"],
      "codex",
      palette,
      view,
      settled,
    );
    expect(softVertices(live.picture)).toBeGreaterThan(
      softVertices(idle.picture),
    );
    expect(idle.tags.map((a) => a.key)).toEqual(["claude", "codex"]);
  });

  it("moves overlapping labels apart and leaves the rest", () => {
    const box = (x: number, top: number) => ({ x, top, width: 60, height: 16 });
    expect(spreadLabels([box(100, 50), box(110, 55), box(300, 52)])).toEqual([
      50, 67, 52,
    ]);
  });

  it("says the routing in words", () => {
    expect(routingSummary([], null)).toBe(
      "Routing: no turns yet in this session.",
    );
    expect(routingSummary(["claude", "codex", "claude"], "codex")).toBe(
      "Routing: last 3 turns, 2 to Claude, 1 to Codex. Codex is answering now.",
    );
  });
});

describe("ambient backdrop", () => {
  it("reads the busiest window of every shown provider", () => {
    expect(busiestBp(null)).toBe(0);
    expect(busiestBp(fixtures.critical.snapshot)).toBeGreaterThanOrEqual(
      busiestBp(fixtures.known.snapshot),
    );
  });

  it("warms with usage, most at the top", () => {
    expect(warmth(0, 1)).toBe(0);
    expect(warmth(9500, 1)).toBeGreaterThan(warmth(5000, 1));
    expect(warmth(5000, 1)).toBeGreaterThan(warmth(5000, 0.3));
  });

  it("fades into the page toward the bottom", () => {
    expect(presence(0)).toBe(0);
    expect(presence(1)).toBe(1);
  });

  it("keeps the same field on every launch", () => {
    expect(seeds(10)).toEqual(seeds(10));
    for (const s of seeds(50))
      for (const c of s) {
        expect(c).toBeGreaterThanOrEqual(0);
        expect(c).toBeLessThan(1);
      }
  });

  it("draws the field over the page, adding light on a dark one", () => {
    const field = seeds(30);
    const light = backdrop(field, 5000, palette, 8, backdropView(2), 2);
    expect(light.ground).toBeNull();
    expect(softVertices(light)).toBeGreaterThan(0);
    const dark = backdrop(
      field,
      5000,
      { ...palette, paper: [0.1, 0.1, 0.1], ink: [0.9, 0.9, 0.9] },
      8,
      backdropView(2),
      2,
    );
    expect(dark.passes.every((p) => p.kind === "soft" && p.additive)).toBe(
      true,
    );
    expect(light.passes.some((p) => p.kind === "soft" && p.additive)).toBe(
      false,
    );
  });

  it("tells a dark palette from a light one", () => {
    expect(isDark(palette)).toBe(false);
    expect(
      isDark({ ...palette, paper: [0.1, 0.1, 0.1], ink: [0.9, 0.9, 0.9] }),
    ).toBe(true);
  });
});

const call = { summary: "x", ok: true, output_preview: null, edit: null };
const handoff = (brief: string, state: StepRow["state"]): StepRow => ({
  kind: "handoff",
  brief,
  state,
  tool: call,
});
const readRow: StepRow = {
  kind: "read",
  files: 3,
  searches: 1,
  commands: 0,
  state: "done",
  failed: 0,
  tools: [],
};

describe("planner and workers", () => {
  it("takes one worker per hand-off, finished steps as done", () => {
    const list = workers([
      readRow,
      handoff("a", "running"),
      handoff("b", "plain"),
      handoff("c", "failed"),
    ]);
    expect(list).toEqual([
      { brief: "a", state: "running" },
      { brief: "b", state: "done" },
      { brief: "c", state: "failed" },
    ]);
  });

  it("spaces moons evenly round the planner", () => {
    const a = moonAt(0, 4, 0);
    const b = moonAt(2, 4, 0);
    const mid = a.map((v, i) => (v + (b[i] ?? 0)) / 2);
    expect(mid[0]).toBeCloseTo(0);
    expect(mid[2]).toBeCloseTo(0);
  });

  it("draws the planner, you and a moon per worker, each tagged", () => {
    const list = workers([handoff("a", "running"), handoff("b", "done")]);
    const scene = orchestra(list, palette, view, settled, 0);
    expect(orbsOf(scene.picture).length).toBeGreaterThanOrEqual(4);
    expect(scene.tags.map((t) => t.key).sort()).toEqual(
      ["planner", "worker-0", "worker-1", "you"].sort(),
    );
  });

  it("says who is planning with which workers", () => {
    expect(
      orchestraSummary("Claude", [
        { brief: "a", state: "running" },
        { brief: "b", state: "failed" },
      ]),
    ).toBe("Claude is planning with 2 workers: a, working; b, failed.");
  });
});

describe("step path", () => {
  it("runs the steps from the back toward you", () => {
    expect(stepAt(0, 1)).toBe(1);
    expect(stepAt(0, 5)).toBeLessThan(stepAt(4, 5));
    expect(trackAt(1)[2]).toBeGreaterThan(trackAt(0)[2]);
  });

  it("tags every step and draws a bead for each", () => {
    const rows = [readRow, handoff("a", "running"), handoff("b", "done")];
    const scene = stepPath(rows, palette, view, settled);
    expect(scene.tags.map((t) => t.key)).toEqual([
      "step-0",
      "step-1",
      "step-2",
    ]);
    expect(orbsOf(scene.picture).length).toBeGreaterThanOrEqual(rows.length);
    expect(softVertices(scene.picture)).toBeGreaterThan(0);
  });
});

describe("tag placement", () => {
  it("keeps a label near an edge whole inside the panel", () => {
    const placed = placeTags(
      [{ key: "k", at: [0, 0, 0], below: false }],
      view,
      100,
      100,
      () => 300,
      10,
    );
    expect(placed[0]?.x).toBe(50);
  });
});
