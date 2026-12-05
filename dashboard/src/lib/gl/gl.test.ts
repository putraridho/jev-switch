import { describe, expect, it } from "vitest";
import { fixtures } from "../ipc/fixtures";
import type { ChatMessage } from "../ipc/chat-bindings/ChatMessage";
import type { ChatProviderStatus } from "../ipc/chat-bindings/ChatProviderStatus";
import {
  backdrop,
  busiestBp,
  isDark,
  presence,
  seeds,
  warmth,
} from "./backdrop";
import {
  arcLift,
  arcPoint,
  blockSize,
  constellation,
  recentRoutes,
  ring,
  routeCounts,
  routingSummary,
  stars,
  type Star,
} from "./constellation";
import { SPHERE_VERTICES, STRIDE, sphere, sphereRings } from "./geometry";
import {
  PITCH,
  orbitCamera,
  parseColor,
  project,
  turn,
  type Vec3,
} from "./math";
import type { Palette } from "./palette";

const palette: Palette = {
  paper: [1, 1, 1],
  ink: [0, 0, 0],
  muted: [0.4, 0.4, 0.4],
  faint: [0.5, 0.5, 0.5],
  rule: [0.9, 0.9, 0.9],
  alert: [1, 0, 0],
};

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
    const camera = orbitCamera({ yaw: 0.4, pitch: 0.6, distance: 20 }, 2);
    const p = project(camera, [0, 0, 0], 400, 200);
    expect(p?.x).toBeCloseTo(200);
    expect(p?.y).toBeCloseTo(100);
  });

  it("leaves out a point behind the camera", () => {
    const camera = orbitCamera({ yaw: 0, pitch: 0.2, distance: 10 }, 1);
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
  it("builds a round sphere: every vertex at the radius, its normal pointing out", () => {
    const out: number[] = [];
    sphere(out, [1, 2, 3], 2, [0, 0, 0]);
    expect(out.length / STRIDE).toBe(SPHERE_VERTICES);
    for (let i = 0; i < out.length; i += STRIDE) {
      const x = (out[i] ?? 0) - 1;
      const y = (out[i + 1] ?? 0) - 2;
      const z = (out[i + 2] ?? 0) - 3;
      expect(Math.hypot(x, y, z)).toBeCloseTo(2);
      expect(
        Math.hypot(out[i + 3] ?? 0, out[i + 4] ?? 0, out[i + 5] ?? 0),
      ).toBeCloseTo(1);
    }
    const rings: number[] = [];
    sphereRings(rings, [0, 0, 0], 1, [0, 0, 0]);
    expect(rings.length % (2 * STRIDE)).toBe(0);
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

  it("grows a block with plan use and arcs newer turns higher", () => {
    expect(blockSize(9000)).toBeGreaterThan(blockSize(1000));
    expect(blockSize(null)).toBe(blockSize(0));
    expect(arcLift(3)).toBeGreaterThan(arcLift(2));
  });

  it("starts an arc at you and ends it on the provider", () => {
    const to: Vec3 = [5, 2, -3];
    expect(arcPoint(to, 4, 0).map(Math.abs)).toEqual([0, 0, 0]);
    expect(arcPoint(to, 4, 1)).toEqual(to);
    expect(arcPoint(to, 4, 0.5)[1]).toBeGreaterThan(to[1]);
  });

  it("draws rings only for a provider that isn't signed in", () => {
    const solid = constellation([star()], [], null, palette, 0);
    const off = constellation([star({ ready: false })], [], null, palette, 0);
    expect(off.frame.triangles.length).toBeLessThan(
      solid.frame.triangles.length,
    );
    expect(off.frame.lines.length).toBeGreaterThan(0);
    expect(solid.frame.lines).toHaveLength(0);
  });

  it("colours a raised provider with the alert colour", () => {
    const scene = constellation([star({ raised: true })], [], null, palette, 0);
    // The second sphere (after you) is the provider; its first vertex's colour.
    const colour = scene.frame.triangles.slice(
      SPHERE_VERTICES * STRIDE + 6,
      SPHERE_VERTICES * STRIDE + 9,
    );
    expect(colour).toEqual([...palette.alert]);
  });

  it("draws one arc per turn and a pulse only while a turn runs", () => {
    const list = [star(), star({ provider: "codex" })];
    const idle = constellation(list, ["claude", "codex"], null, palette, 0);
    expect(idle.frame.points).toHaveLength(0);
    const live = constellation(list, ["claude"], "codex", palette, 0.5);
    expect(live.frame.points.length / STRIDE).toBe(7);
    expect(idle.anchors.map((a) => a.provider)).toEqual(["claude", "codex"]);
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
    expect(warmth(9500, 1)).toBeGreaterThan(warmth(9500, 0.3));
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

  it("draws one point per seed, larger on a dark ground", () => {
    const field = seeds(20);
    const light = backdrop(field, 5000, palette, 0, 2, false);
    const dark = backdrop(field, 5000, palette, 0, 2, true);
    expect(light.points.length / STRIDE).toBe(20);
    expect(dark.pointSize).toBeGreaterThan(light.pointSize);
  });

  it("tells a dark palette from a light one", () => {
    expect(isDark(palette)).toBe(false);
    expect(
      isDark({ ...palette, paper: [0.1, 0.1, 0.1], ink: [0.9, 0.9, 0.9] }),
    ).toBe(true);
  });
});
