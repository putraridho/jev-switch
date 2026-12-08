// The dense layer the night scenes share (DESIGN: Flashboard 3D, locked 8 Dec 2026): a deep
// field of dust, a swarm around each body, and sheaves of dotted strands that carry a turn.
// Intensity comes from density, depth and flow, never blur or bloom: many small waffle dots,
// which on a dark ground add up to brightness (a glow pass). Fixed seeds, so the same state
// always draws the same picture, and nothing jumps between frames. Pure.

import { mark, rgba, type Pass } from "./geometry";
import { add, clamp, normalize, sub, type Vec3, type View } from "./math";
import type { Palette } from "./palette";

/** A seeded generator in 0..1 (Park–Miller), the same sequence on every launch. */
export function seeded(seed: number): () => number {
  let s = Math.max(1, Math.floor(seed) % 2147483647);
  return () => {
    s = (s * 16807) % 2147483647;
    return (s - 1) / 2147483646;
  };
}

/** A rough normal deviate from `rnd` (sum of four), about −3.4..3.4. */
export function gaussian(rnd: () => number): number {
  let u = 0;
  for (let i = 0; i < 4; i++) u += rnd();
  return (u - 2) / 0.58;
}

/** Whether a scene on this palette's desk glows: light adds up on a dark ground only. */
export function glows(palette: Palette): boolean {
  const desk: Vec3 = palette.desk;
  return 0.2126 * desk[0] + 0.7152 * desk[1] + 0.0722 * desk[2] < 0.5;
}

/** One speck: where it sits, how large (a factor on the base size), its own phase. */
export type Speck = { p: Vec3; s: number; ph: number };

/** `n` specks in a flattened disc around the origin, from radius `inner` to `outer`, about
 * `height` thick around `y`: the deep field. A few grains are larger. */
export function disc(
  seed: number,
  n: number,
  inner: number,
  outer: number,
  y: number,
  height: number,
): Speck[] {
  const rnd = seeded(seed);
  return [...Array<number>(n).keys()].map((): Speck => {
    const a = rnd() * Math.PI * 2;
    const d = inner + Math.pow(rnd(), 0.6) * (outer - inner);
    return {
      p: [Math.cos(a) * d, y + gaussian(rnd) * height, Math.sin(a) * d],
      s: rnd() < 0.06 ? 2.4 : 0.7 + rnd(),
      ph: rnd() * Math.PI * 2,
    };
  });
}

/** `n` specks round a unit body, most just outside it (1.35..2.2 radii), a little flattened:
 * a swarm, scaled to a body's radius when drawn. */
export function shell(seed: number, n: number): Speck[] {
  const rnd = seeded(seed);
  return [...Array<number>(n).keys()].map((): Speck => {
    const v = normalize([gaussian(rnd), gaussian(rnd) * 0.8, gaussian(rnd)]);
    const d = 1.35 + Math.abs(gaussian(rnd)) * 0.8;
    return {
      p: [v[0] * d, v[1] * d, v[2] * d],
      s: 0.5 + rnd() * 0.9,
      ph: rnd() * Math.PI * 2,
    };
  });
}

/** A twinkle for a speck at time `t`: 0.75..1. Held at 1 when nothing moves. */
export const twinkle = (ph: number, t: number): number =>
  0.75 + 0.25 * Math.sin(t * 1.3 + ph);

/** How a speck fades with distance from the eye: near ones full, far ones down to a quarter. */
export function depthFade(view: View, p: Vec3, far = 34): number {
  const d = sub(p, view.eye);
  return clamp(1.5 - Math.hypot(d[0], d[1], d[2]) / far, 0.25, 1);
}

/**
 * The specks of `swarm` round `centre`, scaled by `radius` and `grow` (a live body breathes),
 * turned `spin` about the vertical. `accent(speck)` says which take the accent colour.
 */
export function swarmAt(
  out: Pass,
  view: View,
  swarm: readonly Speck[],
  centre: Vec3,
  radius: number,
  spin: number,
  ink: Vec3,
  accentColour: Vec3,
  alpha: number,
  size: number,
  accent: (s: Speck) => boolean,
  t: number,
): void {
  if (radius <= 0.01 || alpha <= 0) return;
  for (const s of swarm) {
    const a = (spin + s.ph) * 0.2;
    const cs = Math.cos(a);
    const sn = Math.sin(a);
    const p: Vec3 = add(centre, [
      (s.p[0] * cs - s.p[2] * sn) * radius,
      s.p[1] * radius,
      (s.p[0] * sn + s.p[2] * cs) * radius,
    ]);
    const k = (0.6 + 0.4 * Math.sin(t * 2 + s.ph)) * depthFade(view, p);
    mark(
      out.data,
      p,
      size * s.s,
      view,
      rgba(accent(s) ? accentColour : ink, alpha * k),
    );
  }
}

/** One strand of a sheaf: how high it rises, how far it bows sideways, where in the target
 * it lands, and its phase and speed along the way. */
export type Strand = {
  lift: number;
  side: number;
  end: Vec3;
  ph: number;
  speed: number;
};

/** `n` strands that rise about `lift`, bow about `side` and land within `spread` of the
 * target's centre: a sheaf that fans out mid-flight and pinches at both ends. */
export function sheaf(
  seed: number,
  n: number,
  lift: number,
  side: number,
  spread: number,
): Strand[] {
  const rnd = seeded(seed);
  return [...Array<number>(n).keys()].map((): Strand => ({
    lift: lift + gaussian(rnd) * 0.5,
    side: gaussian(rnd) * side,
    end: [
      gaussian(rnd) * spread,
      gaussian(rnd) * spread,
      gaussian(rnd) * spread,
    ],
    ph: rnd(),
    speed: 0.18 + rnd() * 0.14,
  }));
}

/** A point `u` (0..1) along strand `s` from `from` to `to`: a curve that rises `s.lift`
 * above the start's height, bows `s.side` across the way and settles into `s.end`. */
export function strandPoint(from: Vec3, to: Vec3, s: Strand, u: number): Vec3 {
  const k = 1 - u;
  const dx = to[0] - from[0];
  const dz = to[2] - from[2];
  const l = Math.hypot(dx, dz) || 1;
  const bow = Math.sin(Math.PI * u) * s.side;
  const top = from[1] + s.lift;
  return [
    from[0] * k + to[0] * u + (-dz / l) * bow + s.end[0] * u * u,
    from[1] * k * k + 2 * k * u * top + to[1] * u * u + s.end[1] * u * u,
    from[2] * k + to[2] * u + (dx / l) * bow + s.end[2] * u * u,
  ];
}

/** The deep field: each speck of `specks` twinkling at time `t`, one in ten warm (`accent`),
 * fainter with distance. */
export function dustField(
  out: Pass,
  view: View,
  specks: readonly Speck[],
  ink: Vec3,
  accent: Vec3,
  alpha: number,
  t: number,
): void {
  if (alpha <= 0) return;
  specks.forEach((s, i) => {
    mark(
      out.data,
      s.p,
      0.034 * s.s,
      view,
      rgba(
        i % 10 === 0 ? accent : ink,
        alpha * twinkle(s.ph, t) * depthFade(view, s.p),
      ),
    );
  });
}

/** A field every night scene can share: the same disc of dust round the origin. */
export const FIELD = disc(7, 1400, 2, 19, 1, 2.4);
