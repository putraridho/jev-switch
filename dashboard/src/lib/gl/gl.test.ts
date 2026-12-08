import { describe, expect, it } from "vitest";
import { fixtures } from "../ipc/fixtures";
import type { ChatMessage } from "../ipc/chat-bindings/ChatMessage";
import type { ChatProviderStatus } from "../ipc/chat-bindings/ChatProviderStatus";
import {
  backdrop,
  backdropView,
  busiestBp,
  presence,
  seeds,
  warmth,
} from "./backdrop";
import {
  YOU,
  accentDots,
  arcLift,
  arcPoint,
  constellation,
  filledDots,
  orbRadius,
  recentRoutes,
  ring,
  routeCounts,
  routingSummary,
  stars,
  swarmSize,
  type Star,
} from "./constellation";
import {
  HOLLOW_SHIFT,
  SOFT_STRIDE,
  mark,
  marks,
  pass,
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
import {
  GLOBE_DOTS,
  SETTLED,
  globe,
  placeTags,
  sphereDots,
  spreadLabels,
  type GlobeLook,
} from "./night";
import { moonAt, orchestra, orchestraSummary, workers } from "./orchestra";
import type { StepRow } from "../chat/steps";
import { glows } from "./dust";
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

/** Vertices a picture draws. */
const softVertices = (picture: Picture): number =>
  picture.passes.reduce((n, p) => n + p.data.length / SOFT_STRIDE, 0);
/** Each mark a picture's pass draws: its colour and whether it is hollow. */
const marksOf = (data: readonly number[]) =>
  [...Array<number>(data.length / SOFT_STRIDE / 6).keys()].map((k) => {
    const at = k * 6 * SOFT_STRIDE;
    return {
      hollow: (data[at + 3] ?? 0) >= HOLLOW_SHIFT,
      colour: data.slice(at + 5, at + 8),
    };
  });
/** The scene's bodies: its last pass (globes and you). */
const bodiesOf = (picture: Picture) =>
  marksOf(picture.passes[picture.passes.length - 1]?.data ?? []);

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
  it("faces a mark to the camera and carries its colour", () => {
    const out: number[] = [];
    mark(out, [0, 0, 0], 1, view, [1, 0.5, 0, 0.25]);
    expect(out.length / SOFT_STRIDE).toBe(6);
    expect(out.slice(5, 9)).toEqual([1, 0.5, 0, 0.25]);
    expect(marksOf(out)[0]?.hollow).toBe(false);
  });

  it("tells a hollow mark by its shifted uv, and skips an empty one", () => {
    const out: number[] = [];
    mark(out, [0, 0, 0], 1, view, [0, 0, 0, 1], true);
    expect(marksOf(out)[0]?.hollow).toBe(true);
    mark(out, [0, 0, 0], 0, view, [0, 0, 0, 1]);
    mark(out, [0, 0, 0], 1, view, [0, 0, 0, 0]);
    expect(out.length / SOFT_STRIDE).toBe(6);
  });

  it("spreads globe dots over the unit sphere, top first", () => {
    const dots = sphereDots(GLOBE_DOTS);
    expect(dots).toHaveLength(100);
    for (const d of dots) expect(Math.hypot(...d)).toBeCloseTo(1);
    expect(dots[0]?.[1]).toBeCloseTo(1);
    expect(dots[99]?.[1]).toBeCloseTo(-1);
  });

  it("fills a globe's dots to the plan, accent past the warning mark", () => {
    const look: GlobeLook = {
      filled: 86,
      ink: [0, 0, 0],
      accent: [1, 0, 0],
      empty: [0.5, 0.5, 0.5],
      ground: [1, 1, 1],
      breath: 1,
    };
    const out = pass();
    globe(out, view, [0, 0, 0], 1, look, 0);
    const dots = marksOf(out.data).filter(
      (m) => m.colour.join() !== "1,1,1" && m.colour.join() !== "0.5,0.5,0.5",
    );
    // 100 dots + the ground disc + the outline; of the dots, 86 filled, 6 in the accent.
    expect(marks(out)).toBe(100 + 1 + 48);
    expect(dots.filter((m) => !m.hollow)).toHaveLength(86);
    expect(dots.filter((m) => m.colour.join() === "1,0,0")).toHaveLength(6);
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

  it("grows a globe with plan use and arcs newer turns higher", () => {
    expect(orbRadius(9000)).toBeGreaterThan(orbRadius(1000));
    expect(orbRadius(null)).toBe(orbRadius(0));
    expect(arcLift(3)).toBeGreaterThan(arcLift(2));
  });

  it("gives a globe one filled dot per percent of the plan", () => {
    expect(filledDots(8649)).toBe(86);
    expect(filledDots(null)).toBe(0);
    expect(filledDots(12000)).toBe(100);
    expect(accentDots(8649)).toBe(6);
    expect(accentDots(5000)).toBe(0);
  });

  it("starts an arc at you and ends it on the provider", () => {
    const to: Vec3 = [5, 2, -3];
    expect(arcPoint(to, 4, 0).map((c) => c + 0)).toEqual([0, YOU[1], 0]);
    expect(arcPoint(to, 4, 1)).toEqual(to);
    expect(arcPoint(to, 4, 0.5)[1]).toBeGreaterThan(to[1]);
  });

  it("draws a provider that isn't set up as hollow dots, labelled under it", () => {
    const off = constellation(
      [star({ ready: false })],
      [],
      null,
      palette,
      view,
      settled,
    );
    const ghost = bodiesOf(off.picture).filter((m) => m.hollow);
    expect(ghost.length).toBeGreaterThan(40);
    expect(bodiesOf(off.picture).filter((m) => !m.hollow)).toHaveLength(1); // you
    expect(off.tags[0]?.below).toBe(true);
    const on = constellation([star()], [], null, palette, view, settled);
    expect(
      bodiesOf(on.picture).filter((m) => !m.hollow).length,
    ).toBeGreaterThan(60);
    expect(on.tags[0]?.below).toBe(false);
  });

  it("colours a raised provider's dots past 80 with the alert colour", () => {
    const scene = constellation(
      [star({ usedBp: 9000, raised: true })],
      ["claude"],
      null,
      palette,
      view,
      settled,
    );
    const red = (m: { colour: number[] }) => m.colour.join() === "1,0,0";
    expect(bodiesOf(scene.picture).filter(red)).toHaveLength(10);
    expect(marksOf(scene.picture.passes[2]?.data ?? []).every(red)).toBe(true);
  });

  it("springs the globes in from nothing", () => {
    const start = constellation([star()], [], null, palette, view, {
      ...settled,
      intro: 0,
    });
    expect(bodiesOf(start.picture)).toHaveLength(0);
    const end = constellation([star()], [], null, palette, view, settled);
    expect(bodiesOf(end.picture).length).toBeGreaterThan(100);
  });

  it("draws on the night panel's ground and adds a running dot only while a turn runs", () => {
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

  it("glows (adds its light up) on a dark desk only", () => {
    const light: Palette = { ...palette, desk: [0.96, 0.95, 0.93] };
    const passes = (p: Palette) =>
      constellation([star()], ["claude"], "claude", p, view, settled).picture
        .passes;
    expect(glows(palette)).toBe(true);
    expect(glows(light)).toBe(false);
    expect(passes(palette).some((p) => p.glow)).toBe(true);
    expect(passes(light).some((p) => p.glow)).toBe(false);
  });

  it("swarms more dust round a provider the more it is used and routed to", () => {
    expect(swarmSize(star({ usedBp: 9000 }), 0)).toBeGreaterThan(
      swarmSize(star({ usedBp: 1000 }), 0),
    );
    expect(swarmSize(star(), 5)).toBeGreaterThan(swarmSize(star(), 1));
    expect(swarmSize(star({ ready: false }), 9)).toBeLessThan(
      swarmSize(star({ usedBp: 0 }), 0),
    );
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

  it("draws the field over the page in filled and hollow dots", () => {
    const light = backdrop(seeds(30), 5000, palette, 8, backdropView(2), 2);
    expect(light.ground).toBeNull();
    const dots = marksOf(light.passes[0]?.data ?? []);
    expect(dots.length).toBeGreaterThan(0);
    expect(dots.some((m) => m.hollow)).toBe(true);
    expect(dots.some((m) => !m.hollow)).toBe(true);
  });

  it("turns dots to the accent only as the plan warms", () => {
    const accent = (heat: number) =>
      marksOf(
        backdrop(seeds(), heat, palette, 8, backdropView(2), 2).passes[0]
          ?.data ?? [],
      ).filter((m) => m.colour.join() === "1,0,0").length;
    expect(accent(0)).toBe(0);
    expect(accent(9500)).toBeGreaterThan(accent(5000));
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
    expect(bodiesOf(scene.picture).length).toBeGreaterThan(100);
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
