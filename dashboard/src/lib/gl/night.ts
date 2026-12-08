// What the night panel's scenes share, in the waffle's language (Usage's 10 × 10 dot
// meter): a globe of 100 dots whose filled share is the plan used (accent past the warning
// mark), dotted paths between two points, a floor of dotted rings, the running dot that
// travels a path while something works, and where labels go. No light, gloss or glow:
// depth is dots behind a globe drawn smaller and fainter. Pure.

import { fade, mark, rgba, type Pass, type Rgba } from "./geometry";
import {
  add,
  clamp,
  dot,
  normalize,
  project,
  scale,
  sub,
  type Vec3,
  type View,
} from "./math";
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
};

export function tones(palette: Palette): Tones {
  return {
    ground: palette.desk,
    ink: palette.ink,
    muted: palette.muted,
    faint: palette.faint,
    alert: palette.alert,
    added: palette.added,
  };
}

/** A globe has as many dots as the waffle has cells, so one dot is one percent. */
export const GLOBE_DOTS = 100;
/** The waffle's warning mark: filled dots from here on take the accent colour. */
export const WARN_DOT = 80;

/** `n` points spread evenly over the unit sphere, top first: the order dots fill in, so a
 * filled share reads as a cap that rises toward the bottom as the plan fills. */
export function sphereDots(n: number): Vec3[] {
  const golden = Math.PI * (3 - Math.sqrt(5));
  return [...Array<number>(n).keys()].map((i): Vec3 => {
    const y = n === 1 ? 0 : 1 - (i / (n - 1)) * 2;
    const r = Math.sqrt(Math.max(0, 1 - y * y));
    return [Math.cos(golden * i) * r, y, Math.sin(golden * i) * r];
  });
}

const GLOBE = sphereDots(GLOBE_DOTS);
const GHOST = sphereDots(56);
/** Dots on a globe's outline. */
const RIM_DOTS = 48;

/** How a globe looks: how many of its dots are filled, and the colours. */
export type GlobeLook = {
  /** Filled dots, 0..100 (the plan used, in percent). */
  filled: number;
  ink: Vec3;
  accent: Vec3;
  empty: Vec3;
  ground: Vec3;
  /** 0..1: how strongly the accent dots show (a live globe breathes). */
  breath: number;
};

/** The dots of the unit sphere `dots`, turned `spin` about the vertical, placed at
 * `centre` × `radius`, each with how much it faces the camera (−1..1), back ones first. */
function placed(
  dots: readonly Vec3[],
  view: View,
  centre: Vec3,
  radius: number,
  spin: number,
): { p: Vec3; k: number; facing: number }[] {
  const cs = Math.cos(spin);
  const sn = Math.sin(spin);
  const toEye = normalize(sub(view.eye, centre));
  return dots
    .map((v, k) => {
      const n: Vec3 = [v[0] * cs - v[2] * sn, v[1], v[0] * sn + v[2] * cs];
      return { p: add(centre, scale(n, radius)), k, facing: dot(n, toEye) };
    })
    .sort((a, b) => a.facing - b.facing);
}

/** A dot's colour and whether it is hollow. */
type DotLook = { colour: Rgba; hollow: boolean };

/** The colour and fill of the `k`-th dot of a globe. */
function globeDot(look: GlobeLook, k: number): DotLook {
  if (k >= look.filled) return { colour: rgba(look.empty, 1), hollow: true };
  if (k >= WARN_DOT)
    return {
      colour: rgba(look.accent, 0.55 + 0.45 * look.breath),
      hollow: false,
    };
  return { colour: rgba(look.ink, 1), hollow: false };
}

/**
 * A globe of 100 dots at `centre`: filled ink dots are the plan used, hollow dots what is
 * left, filled dots past 80 the accent. Behind it a disc of the ground hides the far side,
 * whose dots show smaller and faint; a dotted outline holds its shape.
 */
export function globe(
  out: Pass,
  view: View,
  centre: Vec3,
  radius: number,
  look: GlobeLook,
  spin: number,
): void {
  if (radius <= 0.01) return;
  const dots = placed(GLOBE, view, centre, radius, spin);
  const size = radius * 0.1;
  for (const d of dots) {
    if (d.facing >= 0) continue;
    const look_: DotLook = globeDot(look, d.k);
    mark(
      out.data,
      d.p,
      size * 0.75,
      view,
      fade(look_.colour, 0.18),
      look_.hollow,
    );
  }
  mark(out.data, centre, radius * 1.08, view, rgba(look.ground, 0.92));
  outline(out, view, centre, radius * 1.08, rgba(look.empty, 0.4), size * 0.22);
  for (const d of dots) {
    if (d.facing < 0) continue;
    const look_: DotLook = globeDot(look, d.k);
    mark(
      out.data,
      d.p,
      size * (look_.hollow ? 0.88 : 1),
      view,
      look_.colour,
      look_.hollow,
    );
  }
}

/** A provider that isn't set up: a sparse globe of hollow dots, see-through. */
export function ghostGlobe(
  out: Pass,
  view: View,
  centre: Vec3,
  radius: number,
  colour: Vec3,
  spin: number,
): void {
  if (radius <= 0.01) return;
  for (const d of placed(GHOST, view, centre, radius, spin))
    mark(
      out.data,
      d.p,
      radius * 0.085,
      view,
      rgba(colour, d.facing >= 0 ? 0.6 : 0.16),
      true,
    );
}

/** A circle of small dots in the screen plane around `centre`. */
export function outline(
  out: Pass,
  view: View,
  centre: Vec3,
  radius: number,
  colour: Rgba,
  size: number,
  count = RIM_DOTS,
): void {
  for (let i = 0; i < count; i++) {
    const a = (i / count) * Math.PI * 2;
    mark(
      out.data,
      add(
        centre,
        add(
          scale(view.right, Math.cos(a) * radius),
          scale(view.up, Math.sin(a) * radius),
        ),
      ),
      size,
      view,
      colour,
    );
  }
}

/** A filled dot with a ring around it: you, or whatever works now. */
export function target(
  out: Pass,
  view: View,
  p: Vec3,
  size: number,
  colour: Vec3,
  ring: Vec3,
  ringAlpha = 0.5,
): void {
  mark(out.data, p, size, view, rgba(colour, 1));
  mark(out.data, p, size * 2.2, view, rgba(ring, ringAlpha), true);
}

/** Concentric dotted rings on the floor around the centre, `strong` drawn darker. */
export function floorDots(
  out: Pass,
  view: View,
  t: Tones,
  radii: readonly number[],
  strong: number,
  size = 0.045,
): void {
  for (const r of radii) {
    const n = Math.round(r * 9);
    for (let i = 0; i < n; i++) {
      const a = (i / n) * Math.PI * 2;
      mark(
        out.data,
        [Math.cos(a) * r, FLOOR, Math.sin(a) * r],
        size,
        view,
        rgba(t.faint, r === strong ? 0.6 : 0.32),
      );
    }
  }
}

/** A dotted line: a mark at each of `points`, sized and coloured by how far along it is. */
export function dotted(
  out: Pass,
  points: readonly Vec3[],
  view: View,
  size: (u: number) => number,
  colour: (u: number) => Rgba,
): void {
  const last = Math.max(1, points.length - 1);
  points.forEach((p, i) => {
    mark(out.data, p, size(i / last), view, colour(i / last));
  });
}

/** The running dot `u` (0..1) of the way along `path`: a filled dot with a ring, and a few
 * dots trailing behind it, smaller and fainter. */
export function runner(
  out: Pass,
  path: readonly Vec3[],
  u: number,
  colour: Vec3,
  view: View,
  size = 1,
): void {
  const last = path.length - 1;
  const head = Math.round(clamp(u, 0, 1) * last);
  for (let k = 6; k >= 1; k--) {
    const p = path[head - k * 2];
    if (p !== undefined)
      mark(
        out.data,
        p,
        (0.12 - k * 0.012) * size,
        view,
        rgba(colour, 1 - k * 0.13),
      );
  }
  const tip = path[head];
  if (tip !== undefined)
    target(out, view, tip, 0.14 * size, colour, colour, 0.55);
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

/** What moves, at the moment drawn. */
export type Motion = {
  /** Seconds since the scene appeared: globes spring in, their dots fill and the newest
   * path draws itself on over the first two. Pass `SETTLED` for the finished frame. */
  intro: number;
  /** How far along its path the running dot is, 0..1. */
  pulse: number;
  /** A breath for whatever is working, 0..1. */
  breath: number;
};

/** An `intro` long past the entrance: the finished frame. */
export const SETTLED = 99;

/** Where a label goes in a night scene: `key` names what it labels; `below` hangs it under
 * the point instead of standing it on top. */
export type Tag = {
  key: string;
  at: Vec3;
  below: boolean;
  /** Where the label hangs instead (under the point) when it would cover another. */
  flip?: Vec3;
};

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
  const onCanvas = (key: string, at: Vec3, below: boolean): Placed | null => {
    const p = project(view.matrix, at, width, height);
    if (p === null) return null;
    // Kept whole inside the panel: a label near an edge slides in rather than being cut.
    const half = Math.min(widthOf(key), width) / 2;
    const x = Math.min(Math.max(p.x, half), width - half);
    return { key, x, y: p.y, below };
  };
  const boxOf = (l: Placed): LabelBox => ({
    x: l.x,
    top: l.below ? l.y : l.y - lineHeight,
    width: widthOf(l.key),
    height: lineHeight,
  });
  const meets = (a: LabelBox, b: LabelBox): boolean =>
    Math.abs(a.x - b.x) < (a.width + b.width) / 2 &&
    a.top < b.top + b.height &&
    a.top + a.height > b.top;
  const first = tags.map((tag) => onCanvas(tag.key, tag.at, tag.below));
  // A label that would cover another hangs on its other side when that side is clear.
  const placed = tags.flatMap((tag, i): Placed[] => {
    const here = first[i];
    if (here === null || here === undefined) return [];
    const others = first.flatMap((o, j): LabelBox[] =>
      j !== i && o !== null ? [boxOf(o)] : [],
    );
    if (tag.flip === undefined || !others.some((o) => meets(boxOf(here), o)))
      return [here];
    const there = onCanvas(tag.key, tag.flip, true);
    return [
      there !== null && !others.some((o) => meets(boxOf(there), o))
        ? there
        : here,
    ];
  });
  const tops = spreadLabels(placed.map(boxOf));
  return placed.map((l, i) => {
    const top = tops[i] ?? l.y;
    return { ...l, y: l.below ? top : top + lineHeight };
  });
}
