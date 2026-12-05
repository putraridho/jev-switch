// A turn's steps as a path through space (Chat's right rail, "This turn"; Lunagraph
// "Flashboard · 3D v2", frame 3): each step is a bead on a track that comes toward you, the
// oldest far back and faint, the newest in front. Reads are small clusters, edits and
// commands single beads (a command wears a ring, a failed one turns to the alert colour),
// and a hand-off to a worker branches a filament up to a moon. Running steps breathe, a
// comet climbs each running hand-off, and a light runs the finished track. Pure.

import type { StepRow } from "../chat/steps";
import {
  billboard,
  rgba,
  ribbon,
  softPass,
  type Orb,
  type Picture,
} from "./geometry";
import { add, mix, type Vec3, type View } from "./math";
import { comet, dial, glow, tones, type Motion, type Tag } from "./night";
import type { Palette } from "./palette";

/** The camera's target and where it looks from. */
export const PATH_TARGET: Vec3 = [-0.6, 1, -2.2];
export const PATH_VIEW = { yaw: -0.12, pitch: 0.42, distance: 15 } as const;
/** Samples along the track. */
const TRACK_SAMPLES = 120;

/** The track at `u` (0..1): from the back left, curving toward you on the right. */
export function trackAt(u: number): Vec3 {
  return [
    -8 + u * 14,
    0.25 * Math.sin(u * Math.PI * 2.2),
    -7 + u * 7 + Math.sin(u * Math.PI) * 2.6,
  ];
}

/** How far along the track the `i`-th of `n` steps sits. */
export function stepAt(i: number, n: number): number {
  return n <= 1 ? 1 : 0.06 + (i / (n - 1)) * 0.9;
}

/** Where a hand-off's worker floats, above its bead. */
function moonOver(p: Vec3, i: number): Vec3 {
  return add(p, [0.2, 2.1 + (i % 2) * 0.5, -0.4]);
}

export type PathScene = { picture: Picture; tags: Tag[] };

/**
 * The path for `rows` at the moment in `motion`. Tags are "step-<i>": over a hand-off's
 * moon, otherwise alternately under and over the track so neighbours don't collide.
 */
export function stepPath(
  rows: readonly StepRow[],
  palette: Palette,
  view: View,
  motion: Motion,
): PathScene {
  const t = tones(palette);
  const n = rows.length;
  const track = [...Array<number>(TRACK_SAMPLES + 1).keys()].map((k) =>
    trackAt(k / TRACK_SAMPLES),
  );
  const firstRunning = rows.findIndex((r) => r.state === "running");
  const finished =
    firstRunning < 0 ? 1 : stepAt(Math.max(0, firstRunning - 1), n);

  const rail = softPass("ribbon", false, true);
  ribbon(
    rail.data,
    track,
    view,
    () => 0.03,
    (u) => rgba(t.faint, 0.2 + 0.3 * u),
  );
  const lit = softPass("ribbon", false, true);
  ribbon(
    lit.data,
    track.slice(0, Math.round(finished * TRACK_SAMPLES) + 1),
    view,
    (u) => 0.05 * (0.4 + 0.6 * u),
    (u) => rgba(t.ink, 0.25 + 0.45 * u),
  );

  const orbs: Orb[] = [];
  const halos = softPass("glow", true, true);
  const branches = softPass("ribbon", false, true);
  const tail = softPass("ribbon", true, true);
  const bloom = softPass("glow", true, false);
  const tags: Tag[] = rows.map((row, i): Tag => {
    const p = trackAt(stepAt(i, n));
    const running = row.state === "running";
    const failed = row.state === "failed";
    const colour = failed
      ? t.alert
      : running
        ? mix(t.ink, t.warm, 0.4)
        : mix(t.ink, t.muted, 0.2);
    const lit = running ? 0.7 : failed ? 0.4 : 0.05;
    const surface = glow(colour, failed ? t.alert : t.warm, lit);
    if (running)
      billboard(
        halos.data,
        p,
        1 + motion.breath * 0.25,
        view,
        rgba(t.warm, 0.22),
      );
    if (failed) billboard(halos.data, p, 0.9, view, rgba(t.alert, 0.22));
    if (row.kind === "read") {
      for (let k = 0; k < 3; k++)
        orbs.push({
          centre: add(p, [(k - 1) * 0.32, 0.1 * (k % 2), 0]),
          radius: 0.17,
          material: surface,
        });
    } else if (row.kind === "handoff") {
      orbs.push({ centre: p, radius: 0.22, material: surface });
      const moon = moonOver(p, i);
      const stem = [...Array<number>(25).keys()].map((k): Vec3 => {
        const u = k / 24;
        return [
          p[0] + (moon[0] - p[0]) * u,
          p[1] + (moon[1] - p[1]) * Math.sin((u * Math.PI) / 2),
          p[2] + (moon[2] - p[2]) * u,
        ];
      });
      ribbon(
        branches.data,
        stem,
        view,
        (u) => 0.035 * (0.5 + 0.5 * u),
        (u) => rgba(colour, 0.35 + 0.4 * u),
      );
      orbs.push({
        centre: moon,
        radius: 0.32,
        material: glow(colour, row.state === "done" ? t.added : t.warm, lit),
      });
      if (running) {
        billboard(
          halos.data,
          moon,
          1.1,
          view,
          rgba(t.warm, 0.16 + 0.1 * motion.breath),
        );
        comet(
          tail,
          bloom,
          stem,
          (motion.pulse + i * 0.3) % 1,
          t.warm,
          view,
          0.5,
        );
      }
      return {
        key: `step-${String(i)}`,
        at: add(moon, [0, 0.55, 0]),
        below: false,
      };
    } else {
      orbs.push({
        centre: p,
        radius: row.kind === "edit" ? 0.3 : 0.26,
        material: surface,
      });
      if (row.kind === "command")
        ribbon(
          branches.data,
          dial(view, p, 0.5, 1, 48),
          view,
          () => 0.025,
          () => rgba(colour, 0.6),
        );
    }
    const above = i % 2 === 1;
    return {
      key: `step-${String(i)}`,
      at: add(p, [0, above ? 0.6 : -0.6, 0]),
      below: !above,
    };
  });
  // A light running the finished track up to the current step.
  if (firstRunning >= 0)
    comet(
      tail,
      null,
      track.slice(0, Math.round(finished * TRACK_SAMPLES) + 1),
      (motion.pulse * 0.6) % 1,
      t.warm,
      view,
      0.6,
    );

  return {
    picture: {
      ground: t.ground,
      fog: t.ground,
      passes: [rail, lit, { kind: "orbs", orbs }, halos, branches, tail, bloom],
    },
    tags,
  };
}
