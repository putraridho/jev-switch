// The ambient backdrop's model (behind the top of Usage; DESIGN: Flashboard 3D, locked 8 Dec
// 2026): thousands of the waffle's own dots, filled and hollow, in real perspective, drifting
// toward you and wrapping round; sheaves of dotted threads sweeping across; and a knot above
// the page that the threads pour into as the busiest plan nears its limit. Dots turn to the
// accent colour as the plan fills, most near the top, and fade into the page toward the
// bottom so the meters under it keep their contrast. On a dark page the dots add up to
// light (a glow pass). Pure.

import type { Snapshot } from "../ipc/bindings/Snapshot";
import { gaussian, glows, seeded } from "./dust";
import { mark, pass, rgba, type Picture } from "./geometry";
import { clamp, project, viewFrom, type Vec3, type View } from "./math";
import type { Palette } from "./palette";

/** Dots in the field. */
export const PARTICLES = 4200;
/** The backdrop's frame interval while it moves: 30 fps is plenty for a slow drift. */
export const FRAME_MS = 33;
/** The moment a still frame shows (and motion starts from): the discs well spread. */
export const STILL_TIME = 8;

/** Fixed pseudo-random seeds in 0..1, the same on every launch so the field never jumps.
 * A sine hash, so the dots fall in no visible rows. */
export function seeds(count: number = PARTICLES): Vec3[] {
  const hash = (v: number): number => {
    const x = Math.sin(v) * 43758.5453;
    return x - Math.floor(x);
  };
  return [...Array<number>(count).keys()].map((i): Vec3 => [
    hash(i * 12.9898 + 1),
    hash(i * 78.233 + 2),
    hash(i * 39.425 + 3),
  ]);
}

/** The busiest window across every provider, in basis points; 0 with no reading. */
export function busiestBp(snapshot: Snapshot | null): number {
  let most = 0;
  for (const view of snapshot?.providers ?? []) {
    if (!view.enabled) continue;
    const u = view.usage;
    if (u.state !== "known" && u.state !== "stale") continue;
    for (const meter of u.reading.meters)
      if (meter.kind === "window") most = Math.max(most, meter.used_bp);
  }
  return most;
}

/** How warm a dot at height `sy` (0 bottom, 1 top) is at `heatBp`, 0..1. */
export function warmth(heatBp: number, sy: number): number {
  return clamp((clamp(heatBp, 0, 10000) / 10000) * 1.5 - (1 - sy) * 0.9, 0, 1);
}

/** How much of a dot at height `sy` shows: whole across the top fifth, then fading into
 * the page, gone just above the bottom. */
export function presence(sy: number): number {
  return clamp(sy * 1.35 - 0.1, 0, 1);
}

/** The fixed camera: a little back, looking slightly down so the middle of the field sits
 * at 42% of the band's height, as in the design. */
export function backdropView(aspect: number): View {
  return viewFrom([0, 0, 30], [0, -2.4, 0], aspect, 0.8);
}

/** How deep the dust tunnel runs, and how fast it drifts toward you (units per second). */
const DEPTH = 40;
const DRIFT = 1.6;
/** The design's dot sizes (px on its 1280 x 420 band) over this are world half-sizes. */
const SIZE = 44;
/** Where the camera sits; the tunnel runs from just in front of it back `DEPTH`. */
const EYE_Z = 30;
/** The knot: above the page, where the threads gather as the busiest plan fills. */
const KNOT: Vec3 = [-1, 3.4, EYE_Z - 13];
const KNOT_DUST = (() => {
  const rnd = seeded(5);
  return [...Array<number>(900).keys()].map(() => {
    const k = 1.4 * Math.abs(gaussian(rnd));
    const v: Vec3 = [
      gaussian(rnd) * k,
      gaussian(rnd) * 0.6 * k,
      gaussian(rnd) * k,
    ];
    return {
      v,
      s: 0.5 + rnd(),
      ph: rnd() * Math.PI * 2,
    };
  });
})();
/** The threads: where each starts across the band, how deep, how it bends, its phase and speed. */
const THREADS = (() => {
  const rnd = seeded(9);
  return [...Array<number>(140).keys()].map(() => ({
    y0: (rnd() - 0.7) * 10,
    z0: 8 + rnd() * 26,
    bend: gaussian(rnd),
    ph: rnd(),
    sp: 0.03 + rnd() * 0.05,
  }));
})();
const THREAD_DOTS = 200;

/** A point given as the tunnel's own coordinates (x right, y down, z depth from the eye),
 * in the scene. A little lift with depth keeps the busy part toward the top. */
const placed = (x: number, y: number, z: number): Vec3 => [
  x,
  -y + z * 0.068,
  EYE_Z - z,
];

/**
 * The field at time `t` seconds (a fixed time for a still frame), seen through `view` on a
 * canvas of `aspect` (width / height). One in three dots is hollow, like the waffle's
 * empty cells; a dot is either the ink or, as the plan warms, the accent.
 */
export function backdrop(
  field: readonly Vec3[],
  heatBp: number,
  palette: Palette,
  t: number,
  view: View,
  aspect: number,
): Picture {
  const glow = glows(palette);
  const dots = pass(glow);
  const strength = glow ? 1 : 0.65;
  const heat = clamp(heatBp, 0, 10000) / 10000;
  const spanX = 60 * Math.max(1, aspect / 3);
  /** How high on the canvas a point lands, 0 bottom .. 1 top; null off it. */
  const height = (p: Vec3): number | null => {
    const q = project(view.matrix, p, 1, 1);
    return q === null ? null : 1 - q.y;
  };
  const dot = (
    p: Vec3,
    size: number,
    warm: boolean,
    alpha: number,
    hollow = false,
  ): void => {
    const sy = height(p);
    if (sy === null) return;
    const depth = clamp(1.4 - (EYE_Z - p[2]) / DEPTH, 0.2, 1);
    mark(
      dots.data,
      p,
      size,
      view,
      rgba(warm ? palette.alert : palette.ink, alpha * presence(sy) * depth),
      hollow,
    );
  };

  // Dust drifting toward you; warm from the top as the plan fills.
  field.forEach((seed, i) => {
    const sx: number = seed[0];
    const sy: number = seed[1];
    const sz: number = seed[2];
    const z = ((((sz * DEPTH - t * DRIFT) % DEPTH) + DEPTH) % DEPTH) + 0.6;
    const p = placed((sx - 0.5) * spanX, (sy - 0.5) * 22, z);
    const r = (sx * 7.31 + sy * 3.17) % 1;
    const at = height(p);
    const warm =
      at !== null && warmth(heatBp, clamp(at, 0, 1)) > 0.35 + r * 0.6;
    const big = i % 20 === 0 ? 2.2 : 0.6 + r * 1.1;
    dot(
      p,
      (big * 1.6) / SIZE,
      warm,
      0.7 * strength * (0.7 + 0.3 * Math.sin(t * 1.5 + i)),
      i % 3 === 1,
    );
  });
  // Threads across the band, pulled toward the knot as the plan fills.
  for (const s of THREADS)
    for (let k = 0; k < THREAD_DOTS; k++) {
      const u = (k / THREAD_DOTS + s.ph + t * s.sp) % 1;
      const x = -34 + u * 68;
      const pull = heat * heat * Math.exp(-((x - KNOT[0]) ** 2) / 90);
      const y =
        s.y0 + Math.sin(u * 3.1 + s.bend) * 1.6 + (-KNOT[1] - s.y0) * pull;
      const z = s.z0 + (EYE_Z - KNOT[2] - s.z0) * pull;
      dot(
        placed(x, y, z),
        1.3 / SIZE,
        pull > 0.4,
        (0.22 + 0.6 * pull) * strength,
      );
    }
  // The knot: dense, breathing, only as hot as the plan.
  const breath = 1 + 0.12 * Math.sin(t * 3);
  const knot = 0.7 * heat * heat * strength;
  if (knot > 0.005)
    for (const d of KNOT_DUST) {
      const a = (t * 0.4 + d.ph) * 0.3;
      const cs = Math.cos(a);
      const sn = Math.sin(a);
      dot(
        [
          KNOT[0] + (d.v[0] * cs - d.v[2] * sn) * breath,
          KNOT[1] - d.v[1] * breath,
          KNOT[2] + (d.v[0] * sn + d.v[2] * cs) * breath,
        ],
        (d.s * 1.4) / SIZE,
        heat > 0.8,
        knot,
      );
    }
  return { ground: null, passes: [dots] };
}
