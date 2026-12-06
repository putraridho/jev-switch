// The planner and its workers (Chat's right rail while a turn is orchestrated, Lunagraph
// "Flashboard · 3D v2", frame 3): the provider planning the turn sits in the middle and each
// worker (subagent) it handed work to is a moon on a tilted orbit around it. A running
// worker glows and a comet runs out to it; a finished one goes quiet with a green rim; a
// failed one turns to the alert colour. Pure.

import type { StepRow, StepState } from "../chat/steps";
import {
  billboard,
  rgba,
  ribbon,
  softPass,
  type Orb,
  type Picture,
} from "./geometry";
import { easeOut, mix, spring, type Vec3, type View } from "./math";
import {
  comet,
  filament,
  glow,
  lifted,
  polarFloor,
  tones,
  youMaterial,
  type Motion,
  type Tag,
} from "./night";
import type { Palette } from "./palette";

/** Where a worker stands. */
export type WorkerState = "running" | "done" | "failed";

/** One worker the planner handed work to. */
export type Worker = { brief: string; state: WorkerState };

function workerState(state: StepState): WorkerState {
  if (state === "running" || state === "failed") return state;
  return "done";
}

/** The workers a turn's steps handed work to, in the order they were spawned. */
export function workers(rows: readonly StepRow[]): Worker[] {
  return rows.flatMap((row) =>
    row.kind === "handoff"
      ? [{ brief: row.brief, state: workerState(row.state) }]
      : [],
  );
}

export const PLANNER: Vec3 = [0, 1.4, 0];
const YOU_AT: Vec3 = [-3.2, -0.2, 7.4];
const ORBIT = 5.2;
const TILT = 0.32;
/** The camera's target and the yaw and pitch it starts at. */
export const ORCHESTRA_TARGET: Vec3 = [-0.8, 1, 0.8];
export const ORCHESTRA_VIEW = { yaw: 0.3, pitch: 0.66, distance: 24 } as const;
/** How fast the moons drift round while a worker runs, in radians per second. */
export const DRIFT = 0.12;

/** Where the `i`-th of `n` moons is, the orbit turned by `spin` radians. */
export function moonAt(i: number, n: number, spin: number): Vec3 {
  const a = (i / Math.max(1, n)) * Math.PI * 2 + spin + 0.4;
  const x = Math.cos(a) * ORBIT;
  const z = Math.sin(a) * ORBIT;
  return [
    PLANNER[0] + x,
    PLANNER[1] - z * Math.sin(TILT) + 0.2,
    PLANNER[2] + z * Math.cos(TILT),
  ];
}

export type OrchestraScene = { picture: Picture; tags: Tag[] };

/**
 * The planner and `list` for the moment in `motion`, the orbit turned by `spin`. Tags:
 * "planner", "you" and "worker-<i>". Moons behind the planner are tagged above, the rest
 * below, so no label lands on the planner.
 */
export function orchestra(
  list: readonly Worker[],
  palette: Palette,
  view: View,
  motion: Motion,
  spin: number,
): OrchestraScene {
  const t = tones(palette);
  const n = list.length;
  const grow = (k: number): number => spring(motion.intro * 1.4 - k * 0.1);

  const floor = softPass("ribbon", false, true);
  polarFloor(floor, t, [2.4, ORBIT - 0.6, 7], ORBIT - 0.6);
  const orbitRing = softPass("ribbon", false, true);
  ribbon(
    orbitRing.data,
    [...Array<number>(97).keys()].map((k) => moonAt((k / 96) * n, n, spin)),
    view,
    () => 0.025,
    () => rgba(t.faint, 0.45),
  );

  const plannerRadius = 1.05 * grow(1);
  const orbs: Orb[] = [
    { centre: YOU_AT, radius: 0.38 * grow(0), material: youMaterial(t) },
    {
      centre: PLANNER,
      radius: plannerRadius,
      material: glow(mix(mix(t.ink, t.warm, 0.3), t.muted, 0.25), t.warm, 0.25),
    },
  ];
  const halos = softPass("glow", true, true);
  billboard(
    halos.data,
    PLANNER,
    plannerRadius * (2.6 + motion.breath * 0.5),
    view,
    rgba(t.warm, 0.16),
  );
  const lines = softPass("ribbon", false, true);
  const lineGlow = softPass("ribbon", true, true);
  const tail = softPass("ribbon", true, true);
  const bloom = softPass("glow", true, false);
  filament(
    lines,
    lineGlow,
    lifted(YOU_AT, PLANNER, 1.6),
    view,
    0.06,
    t.ink,
    0.6,
  );

  const tags: Tag[] = [
    {
      key: "planner",
      at: [PLANNER[0], PLANNER[1] - 1.3, PLANNER[2]],
      below: true,
    },
    { key: "you", at: [YOU_AT[0], YOU_AT[1] - 0.7, YOU_AT[2]], below: true },
  ];
  list.forEach((worker, i) => {
    const p = moonAt(i, n, spin);
    const running = worker.state === "running";
    const colour =
      worker.state === "failed"
        ? t.alert
        : worker.state === "done"
          ? mix(t.ink, t.muted, 0.35)
          : mix(t.ink, t.warm, 0.35);
    const rim =
      worker.state === "done"
        ? t.added
        : worker.state === "failed"
          ? t.alert
          : t.warm;
    const r = (running ? 0.5 : 0.42) * grow(2 + i);
    orbs.push({
      centre: p,
      radius: r,
      material: glow(
        colour,
        rim,
        running ? 0.7 : worker.state === "failed" ? 0.4 : 0,
      ),
    });
    if (running)
      billboard(
        halos.data,
        p,
        r * 3.2,
        view,
        rgba(t.warm, 0.18 + 0.1 * motion.breath),
      );
    if (worker.state === "failed")
      billboard(halos.data, p, r * 2.6, view, rgba(t.alert, 0.2));
    const reveal = easeOut(motion.intro * 1.2 - 0.6 - i * 0.12);
    if (reveal > 0.01) {
      const path = lifted(PLANNER, p, 0.6, 48);
      const shown = path.slice(
        0,
        Math.max(2, Math.round(path.length * reveal)),
      );
      filament(
        lines,
        lineGlow,
        shown,
        view,
        0.05,
        colour,
        worker.state === "done" ? 0.3 : 0.75,
      );
      if (running && reveal >= 1)
        comet(
          tail,
          bloom,
          path,
          (motion.pulse + i * 0.37) % 1,
          t.warm,
          view,
          0.7,
        );
    }
    const behind = p[2] < PLANNER[2] - 0.5;
    tags.push({
      key: `worker-${String(i)}`,
      at: [p[0], p[1] + (behind ? 0.75 : -0.75), p[2]],
      below: !behind,
    });
  });

  return {
    picture: {
      ground: t.ground,
      fog: t.ground,
      passes: [
        floor,
        orbitRing,
        { kind: "orbs", orbs },
        halos,
        lineGlow,
        lines,
        tail,
        bloom,
      ],
    },
    tags,
  };
}

/** What the planner scene says, for a screen reader. */
export function orchestraSummary(
  planner: string,
  list: readonly Worker[],
): string {
  const word: Record<WorkerState, string> = {
    running: "working",
    done: "done",
    failed: "failed",
  };
  const each = list.map((w) => `${w.brief}, ${word[w.state]}`).join("; ");
  const count = `${String(list.length)} ${list.length === 1 ? "worker" : "workers"}`;
  return `${planner} is planning with ${count}: ${each}.`;
}
