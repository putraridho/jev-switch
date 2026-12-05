// What a 3D view hands the renderer: flat vertex lists, every vertex position(3), normal(3)
// and colour(3). Builders for the shapes the views use. Pure.

import type { Vec3 } from "./math";

/** Floats per vertex: position, normal, colour. */
export const STRIDE = 9;

/** One picture: lit triangles, unlit lines and round soft points. */
export type Frame = {
  triangles: number[];
  lines: number[];
  points: number[];
  /** Point diameter in CSS pixels. */
  pointSize: number;
  /** Point opacity, 0..1. */
  pointAlpha: number;
};

export function emptyFrame(): Frame {
  return {
    triangles: [],
    lines: [],
    points: [],
    pointSize: 4,
    pointAlpha: 1,
  };
}

const UP: Vec3 = [0, 1, 0];

/** Adds one vertex (lines and points have no real normal: they are drawn unlit). */
export function vertex(
  out: number[],
  p: Vec3,
  colour: Vec3,
  normal: Vec3 = UP,
): void {
  out.push(...p, ...normal, ...colour);
}

/** Each face: its normal and its four corners on the unit cube, counter-clockwise. */
const FACES: readonly (readonly [Vec3, readonly Vec3[]])[] = [
  [
    [1, 0, 0],
    [
      [1, 0, 0],
      [1, 1, 0],
      [1, 1, 1],
      [1, 0, 1],
    ],
  ],
  [
    [-1, 0, 0],
    [
      [0, 0, 1],
      [0, 1, 1],
      [0, 1, 0],
      [0, 0, 0],
    ],
  ],
  [
    [0, 1, 0],
    [
      [0, 1, 0],
      [0, 1, 1],
      [1, 1, 1],
      [1, 1, 0],
    ],
  ],
  [
    [0, -1, 0],
    [
      [0, 0, 0],
      [1, 0, 0],
      [1, 0, 1],
      [0, 0, 1],
    ],
  ],
  [
    [0, 0, 1],
    [
      [1, 0, 1],
      [1, 1, 1],
      [0, 1, 1],
      [0, 0, 1],
    ],
  ],
  [
    [0, 0, -1],
    [
      [0, 0, 0],
      [0, 1, 0],
      [1, 1, 0],
      [1, 0, 0],
    ],
  ],
];
const QUAD = [0, 1, 2, 0, 2, 3] as const;

/** A solid cube of side `size` centred on `centre`: 36 vertices. */
export function cube(
  out: number[],
  centre: Vec3,
  size: number,
  colour: Vec3,
): void {
  for (const face of FACES)
    for (const i of QUAD) {
      const normal = face[0];
      const c = face[1][i];
      if (c === undefined) continue;
      vertex(
        out,
        [
          centre[0] + (c[0] - 0.5) * size,
          centre[1] + (c[1] - 0.5) * size,
          centre[2] + (c[2] - 0.5) * size,
        ],
        colour,
        normal,
      );
    }
}

const EDGES = [
  [0, 1],
  [1, 2],
  [2, 3],
  [3, 0],
  [4, 5],
  [5, 6],
  [6, 7],
  [7, 4],
  [0, 4],
  [1, 5],
  [2, 6],
  [3, 7],
] as const;

/** A cube's twelve edges as line pairs: 24 vertices. */
export function cubeEdges(
  out: number[],
  centre: Vec3,
  size: number,
  colour: Vec3,
): void {
  const e = size / 2;
  const corner = (dx: number, dy: number, dz: number): Vec3 => [
    centre[0] + dx * e,
    centre[1] + dy * e,
    centre[2] + dz * e,
  ];
  const corners: readonly Vec3[] = [
    corner(-1, -1, -1),
    corner(1, -1, -1),
    corner(1, 1, -1),
    corner(-1, 1, -1),
    corner(-1, -1, 1),
    corner(1, -1, 1),
    corner(1, 1, 1),
    corner(-1, 1, 1),
  ];
  for (const edge of EDGES) {
    const from = corners[edge[0]];
    const to = corners[edge[1]];
    if (from === undefined || to === undefined) continue;
    vertex(out, from, colour);
    vertex(out, to, colour);
  }
}

/** A curve sampled at `segments` steps as line pairs. */
export function polyline(
  out: number[],
  at: (u: number) => Vec3,
  segments: number,
  colour: Vec3,
): void {
  for (let s = 0; s < segments; s++) {
    vertex(out, at(s / segments), colour);
    vertex(out, at((s + 1) / segments), colour);
  }
}
