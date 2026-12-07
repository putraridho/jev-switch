// What the night panel's scenes share: their tones, the glowing material, the polar floor,
// lifted curves between two points, a dial in the screen plane, and the comet that runs a
// curve while something works. Pure.

import {
  billboard,
  floorRing,
  rgba,
  ribbon,
  type Material,
  type SoftPass,
} from "./geometry";
import { add, clamp, mix, project, scale, type Vec3, type View } from "./math";
import type { Palette } from "./palette";

/** The floor's height in every night scene. */
export const FLOOR = -0.9;

/** The colours a night scene draws with, from the panel's palette (the theme in use). */
export type Tones = {
  ground: Vec3;
  ink: Vec3;
  muted: Vec3;
  faint: Vec3;
  alert: Vec3;
  added: Vec3;
  /** A warm light: ink leaning toward the alert colour. Glows and comets. */
  warm: Vec3;
};

export function tones(palette: Palette): Tones {
  return {
    ground: palette.desk,
    ink: palette.ink,
    muted: palette.muted,
    faint: palette.faint,
    alert: palette.alert,
    added: palette.added,
    warm: mix(palette.ink, palette.alert, 0.3),
  };
}

/** A glowing orb's surface: `lit` 0 is quiet, 1 is at full glow. */
export function glow(base: Vec3, rim: Vec3, lit: number): Material {
  return {
    base,
    spec: 0.7,
    gloss: 64,
    rim: 0.65,
    rimColour: rim,
    emission: 0.18 + clamp(lit, 0, 1) * 0.4,
    ambient: 0.22,
    alpha: 1,
  };
}

/** The small orb that stands for you. */
export function youMaterial(t: Tones): Material {
  return {
    base: mix(t.muted, t.ink, 0.2),
    spec: 0.5,
    gloss: 40,
    rim: 0.5,
    rimColour: t.warm,
    emission: 0.25,
    ambient: 0.25,
    alpha: 1,
  };
}

/** Concentric floor rings around the centre, `strong` drawn brighter. */
export function polarFloor(
  pass: SoftPass,
  t: Tones,
  radii: readonly number[],
  strong: number,
): void {
  for (const r of radii)
    floorRing(
      pass.data,
      [0, FLOOR, 0],
      r,
      0.025,
      rgba(t.faint, r === strong ? 0.55 : 0.28),
    );
}

/** `samples + 1` points on a curve from `a` to `b` that rises `lift` above the higher end. */
export function lifted(a: Vec3, b: Vec3, lift: number, samples = 40): Vec3[] {
  const top = Math.max(a[1], b[1]) + lift;
  return [...Array<number>(samples + 1).keys()].map((s): Vec3 => {
    const u = s / samples;
    const k = 1 - u;
    return [
      a[0] * k + b[0] * u,
      a[1] * k * k + 2 * k * u * top + b[1] * u * u,
      a[2] * k + b[2] * u,
    ];
  });
}

/** A point on a circle of `radius` around `centre` in the screen plane, `a` radians
 * counterclockwise from the top. */
export function onDial(
  view: View,
  centre: Vec3,
  radius: number,
  a: number,
): Vec3 {
  return add(
    centre,
    add(
      scale(view.right, -Math.sin(a) * radius),
      scale(view.up, Math.cos(a) * radius),
    ),
  );
}

/** A full circle (or, with `turn` under 1, an arc clockwise from the top) on the dial. */
export function dial(
  view: View,
  centre: Vec3,
  radius: number,
  turn = 1,
  samples = 64,
): Vec3[] {
  return [...Array<number>(samples).keys()].map((k) =>
    onDial(view, centre, radius, -(k / (samples - 1)) * turn * Math.PI * 2),
  );
}

/**
 * A comet `u` (0..1) of the way along `path`: a tail fading behind it into `tail` and, when
 * `bloom` is given, a bloom with a white-hot core at its head. `size` scales both.
 */
export function comet(
  tail: SoftPass,
  bloom: SoftPass | null,
  path: readonly Vec3[],
  u: number,
  colour: Vec3,
  view: View,
  size = 1,
): void {
  const last = path.length - 1;
  const head = Math.round(clamp(u, 0, 1) * last);
  const length = Math.max(4, Math.round(last * 0.22));
  const trail = path.slice(Math.max(0, head - length), head + 1);
  if (trail.length > 1)
    ribbon(
      tail.data,
      trail,
      view,
      (k) => (0.03 + 0.09 * k) * size,
      (k) => rgba(colour, k * k * 0.95),
    );
  const tip = path[head];
  if (tip === undefined || bloom === null) return;
  billboard(bloom.data, tip, 0.9 * size, view, rgba(colour, 0.55));
  billboard(
    bloom.data,
    tip,
    0.22 * size,
    view,
    rgba(mix(colour, [1, 1, 1], 0.6), 1),
  );
}

/** A light filament along `points`: tapered at both ends, brightening toward its end,
 * with a wide faint glow around it (added into `halo`). */
export function filament(
  line: SoftPass,
  halo: SoftPass,
  points: readonly Vec3[],
  view: View,
  widest: number,
  colour: Vec3,
  alpha: number,
): void {
  ribbon(
    line.data,
    points,
    view,
    (u) => widest * (0.35 + 0.65 * Math.sin(Math.PI * u)),
    (u) => rgba(colour, alpha * (0.55 + 0.45 * u)),
  );
  ribbon(
    halo.data,
    points,
    view,
    (u) => widest * 4 * Math.sin(Math.PI * u),
    () => rgba(colour, alpha * 0.18),
  );
}

/** What moves, at the moment drawn. */
export type Motion = {
  /** Seconds since the scene appeared: orbs spring in, gauges fill and the newest line
   * draws itself on over the first two. Pass `SETTLED` for the finished frame. */
  intro: number;
  /** How far along its path the running work's comet is, 0..1. */
  pulse: number;
  /** A breath for whatever is working, 0..1. */
  breath: number;
};

/** An `intro` long past the entrance: the finished frame. */
export const SETTLED = 99;

/** A small field of stars around a scene, fixed, kept clear of the middle. */
const STARS: Vec3[] = [...Array<number>(140).keys()]
  .map((i): Vec3 => [
    (((i * 9301 + 49297) % 233280) / 233280 - 0.5) * 60,
    -4 + (((i * 4721 + 1013) % 9973) / 9973) * 26,
    (((i * 271) % 997) / 997 - 0.5) * 60,
  ])
  .filter((p) => Math.hypot(p[0], p[2]) >= 12);

export function starfield(pass: SoftPass, t: Tones, view: View): void {
  STARS.forEach((p, i) => {
    billboard(
      pass.data,
      p,
      0.06 + (i % 5) * 0.025,
      view,
      rgba(mix(t.ink, t.warm, (i % 7) / 7), 0.35 + (i % 3) * 0.2),
    );
  });
}

/** Where a label goes in a night scene: `key` names what it labels; `below` hangs it under
 * the point instead of standing it on top. */
export type Tag = { key: string; at: Vec3; below: boolean };

/** A label's box on the canvas, in CSS pixels: `x` is its centre, `top` its upper edge. */
export type LabelBox = {
  x: number;
  top: number;
  width: number;
  height: number;
};

/** Moves overlapping labels apart: going down the canvas, a label that would cover one
 * above it is pushed just under it. Returns the new tops, in the order given. */
export function spreadLabels(boxes: readonly LabelBox[]): number[] {
  const order = [...boxes.keys()].sort(
    (a, b) => (boxes[a]?.top ?? 0) - (boxes[b]?.top ?? 0),
  );
  const tops = boxes.map((b) => b.top);
  const placed: number[] = [];
  for (const i of order) {
    const box = boxes[i];
    if (box === undefined) continue;
    let top = tops[i] ?? box.top;
    // Each push can land on a label already checked, so look again until it is clear.
    for (let moved = true; moved;) {
      moved = false;
      for (const j of placed) {
        const other = boxes[j];
        const otherTop = tops[j];
        if (other === undefined || otherTop === undefined) continue;
        const apart =
          Math.abs(box.x - other.x) >= (box.width + other.width) / 2;
        if (
          !apart &&
          top < otherTop + other.height &&
          top + box.height > otherTop
        ) {
          top = otherTop + other.height + 1;
          moved = true;
        }
      }
    }
    tops[i] = top;
    placed.push(i);
  }
  return tops;
}

/** A label placed on the canvas, in CSS pixels: `y` is the anchor point (the label's
 * bottom edge, or its top when `below`). */
export type Placed = { key: string; x: number; y: number; below: boolean };

/** Projects `tags` onto a `width` × `height` canvas and moves overlapping labels apart.
 * `widthOf` estimates a label's width; every label is `lineHeight` tall. Tags behind the
 * camera are left out. */
export function placeTags(
  tags: readonly Tag[],
  view: View,
  width: number,
  height: number,
  widthOf: (key: string) => number,
  lineHeight: number,
): Placed[] {
  const placed = tags.flatMap((tag): Placed[] => {
    const p = project(view.matrix, tag.at, width, height);
    if (p === null) return [];
    // Kept whole inside the panel: a label near an edge slides in rather than being cut.
    const half = Math.min(widthOf(tag.key), width) / 2;
    const x = Math.min(Math.max(p.x, half), width - half);
    return [{ key: tag.key, x, y: p.y, below: tag.below }];
  });
  const tops = spreadLabels(
    placed.map((l) => ({
      x: l.x,
      top: l.below ? l.y : l.y - lineHeight,
      width: widthOf(l.key),
      height: lineHeight,
    })),
  );
  return placed.map((l, i) => {
    const top = tops[i] ?? l.y;
    return { ...l, y: l.below ? top : top + lineHeight };
  });
}
