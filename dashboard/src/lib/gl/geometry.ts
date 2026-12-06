// What a 3D view hands the renderer: a Picture, an ordered list of passes. An orb pass is a
// set of lit spheres; a soft pass is a vertex list of quads the fragment shader shapes into
// a glow, a ribbon or a dot. Builders for the shapes the views use. Pure.

import {
  add,
  cross,
  normalize,
  scale,
  sub,
  type Vec3,
  type View,
} from "./math";

/** A colour and its opacity, 0..1 each. */
export type Rgba = readonly [number, number, number, number];

export const rgba = (c: Vec3, alpha: number): Rgba => [c[0], c[1], c[2], alpha];

/** How a lit sphere's surface takes the light. */
export type Material = {
  base: Vec3;
  /** Specular strength and tightness (Blinn-Phong exponent). */
  spec: number;
  gloss: number;
  /** Fresnel rim light: strength and colour. */
  rim: number;
  rimColour: Vec3;
  /** Light the surface gives off on its own (the night panel's orbs glow). */
  emission: number;
  /** The share of the base colour that shows in shadow. */
  ambient: number;
  /** Opacity; under 1 the sphere is glass. */
  alpha: number;
};

export type Orb = { centre: Vec3; radius: number; material: Material };

/** glow: a gaussian disc. ribbon: soft across its width. dot: a crisp disc. */
export type SoftMode = "glow" | "ribbon" | "dot";

export type Pass =
  | { kind: "orbs"; orbs: Orb[] }
  | {
      kind: "soft";
      mode: SoftMode;
      /** Adds light instead of covering (glows on a dark ground). */
      additive: boolean;
      /** Hidden behind orbs drawn earlier. */
      depth: boolean;
      data: number[];
    };

/** One picture: the ground colour (null keeps the page behind) and the passes, in order. */
export type Picture = { ground: Vec3 | null; fog: Vec3; passes: Pass[] };

/** Floats per soft vertex: position(3), uv(2), rgba(4). */
export const SOFT_STRIDE = 9;

export type SoftPass = Extract<Pass, { kind: "soft" }>;

export function softPass(
  mode: SoftMode,
  additive: boolean,
  depth: boolean,
): SoftPass {
  return { kind: "soft", mode, additive, depth, data: [] };
}

function corner(out: number[], p: Vec3, u: number, v: number, c: Rgba): void {
  out.push(p[0], p[1], p[2], u, v, c[0], c[1], c[2], c[3]);
}

/** A quad a-b-c-d (two triangles) with uv running 0..1 across it. */
export function quad(
  out: number[],
  a: Vec3,
  b: Vec3,
  c: Vec3,
  d: Vec3,
  colour: Rgba,
): void {
  corner(out, a, 0, 0, colour);
  corner(out, b, 1, 0, colour);
  corner(out, c, 1, 1, colour);
  corner(out, a, 0, 0, colour);
  corner(out, c, 1, 1, colour);
  corner(out, d, 0, 1, colour);
}

/** A square of half-size `size` at `p`, facing the camera. */
export function billboard(
  out: number[],
  p: Vec3,
  size: number,
  view: View,
  colour: Rgba,
): void {
  const r = scale(view.right, size);
  const u = scale(view.up, size);
  quad(
    out,
    sub(sub(p, r), u),
    sub(add(p, r), u),
    add(add(p, r), u),
    add(sub(p, r), u),
    colour,
  );
}

/** A flat square of half-size `size` on the floor at `p` (a contact shadow). */
export function floorSquare(
  out: number[],
  p: Vec3,
  size: number,
  colour: Rgba,
): void {
  quad(
    out,
    [p[0] - size, p[1], p[2] - size],
    [p[0] + size, p[1], p[2] - size],
    [p[0] + size, p[1], p[2] + size],
    [p[0] - size, p[1], p[2] + size],
    colour,
  );
}

/** A ribbon along `points`, turned to face the camera, `width(u)` wide and coloured
 * `colour(u)` at `u` (0..1) of the way along. */
export function ribbon(
  out: number[],
  points: readonly Vec3[],
  view: View,
  width: (u: number) => number,
  colour: (u: number) => Rgba,
): void {
  const last = points.length - 1;
  const side = (k: number): Vec3 | null => {
    const before = points[Math.max(0, k - 1)];
    const after = points[Math.min(last, k + 1)];
    const here = points[k];
    if (before === undefined || after === undefined || here === undefined)
      return null;
    const along = normalize(sub(after, before));
    return scale(
      normalize(cross(along, normalize(sub(view.eye, here)))),
      width(k / last),
    );
  };
  for (let i = 0; i < last; i++) {
    const p0 = points[i];
    const p1 = points[i + 1];
    const s0 = side(i);
    const s1 = side(i + 1);
    if (p0 === undefined || p1 === undefined || s0 === null || s1 === null)
      continue;
    const u0 = i / last;
    const u1 = (i + 1) / last;
    const c0 = colour(u0);
    const c1 = colour(u1);
    corner(out, sub(p0, s0), u0, 0, c0);
    corner(out, add(p0, s0), u0, 1, c0);
    corner(out, add(p1, s1), u1, 1, c1);
    corner(out, sub(p0, s0), u0, 0, c0);
    corner(out, add(p1, s1), u1, 1, c1);
    corner(out, sub(p1, s1), u1, 0, c1);
  }
}

/** A flat ring of `radius` on the floor around `centre`. */
export function floorRing(
  out: number[],
  centre: Vec3,
  radius: number,
  width: number,
  colour: Rgba,
  segments = 96,
): void {
  const at = (a: number, r: number): Vec3 => [
    centre[0] + Math.cos(a) * r,
    centre[1],
    centre[2] + Math.sin(a) * r,
  ];
  for (let i = 0; i < segments; i++) {
    const a0 = (i / segments) * Math.PI * 2;
    const a1 = ((i + 1) / segments) * Math.PI * 2;
    quad(
      out,
      at(a0, radius - width),
      at(a1, radius - width),
      at(a1, radius + width),
      at(a0, radius + width),
      colour,
    );
  }
}

/** Rings and segments of the shared sphere mesh: smooth at any size the views draw. */
const SPHERE_RINGS = 28;
const SPHERE_SEGMENTS = 40;

/** The unit sphere as triangles, positions only (a unit sphere's normal is its position). */
export function sphereMesh(): Float32Array {
  const at = (r: number, s: number): Vec3 => {
    const lat = (r / SPHERE_RINGS) * Math.PI;
    const lon = (s / SPHERE_SEGMENTS) * Math.PI * 2;
    return [
      Math.sin(lat) * Math.cos(lon),
      Math.cos(lat),
      Math.sin(lat) * Math.sin(lon),
    ];
  };
  const out: number[] = [];
  for (let r = 0; r < SPHERE_RINGS; r++)
    for (let s = 0; s < SPHERE_SEGMENTS; s++) {
      const a = at(r, s);
      const b = at(r + 1, s);
      const c = at(r + 1, s + 1);
      const d = at(r, s + 1);
      for (const v of [a, b, c, a, c, d]) out.push(v[0], v[1], v[2]);
    }
  return new Float32Array(out);
}
