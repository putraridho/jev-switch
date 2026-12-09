// The planner and its workers (Chat's right rail while a turn is orchestrated), in the
// waffle's language: the provider planning the turn is a globe of dots in the middle and
// each worker (subagent) it handed work to is a dot on a dotted, tilted orbit around it. A
// running worker carries a ring that breathes and a dot runs out to it; a finished one is
// a quiet dot in the success colour; a failed one is the accent. Pure.

import type { StepRow, StepState } from "../chat/steps";
import { mark, pass, rgba, type Picture } from "./geometry";
import { easeOut, spring, type Vec3, type View } from "./math";
import {
  dotted,
  floorDots,
  globe,
  lifted,
  runner,
  target,
  tones,
  type Motion,
  type Tag,
} from "./night";
import type { Palette } from "./palette";
import {
  FIELD,
  dustField,
  glows,
  sheaf,
  shell,
  strandPoint,
  swarmAt,
} from "./dust";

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

/** The swarm round the planner, a cluster round each worker, and a running worker's stream. */
const PLANNER_SWARM = shell(21, 700);
const CLUSTER = shell(23, 220);
const STREAM = sheaf(29, 30, 0.6, 0.35, 0.15);
const STREAM_DOTS = 40;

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

  const ground = pass();
  floorDots(ground, view, t, [2.4, ORBIT - 0.6, 7], ORBIT - 0.6);
  dotted(
    ground,
    [...Array<number>(72).keys()].map((k) => moonAt((k / 72) * n, n, spin)),
    view,
    () => 0.03,
    () => rgba(t.faint, 0.55),
  );

  // The dense layer: the field, the planner's swarm (warm while it plans), a cluster per
  // worker (warm while it runs or after it failed) and a stream into each running one.
  const glow = glows(palette);
  const dense = pass(glow);
  const strength = glow ? 0.75 : 0.45;
  dustField(
    dense,
    view,
    FIELD,
    t.ink,
    t.alert,
    (glow ? 0.85 : 0.5) * easeOut(motion.intro * 1.2),
    spin / DRIFT,
  );
  swarmAt(
    dense,
    view,
    PLANNER_SWARM,
    PLANNER,
    1.05 * grow(1),
    spin * 2,
    t.ink,
    t.alert,
    strength,
    0.03,
    (s) => s.ph < 2.6,
    spin / DRIFT,
  );
  list.forEach((worker, i) => {
    const p = moonAt(i, n, spin);
    const hot = worker.state !== "done";
    const running = worker.state === "running";
    swarmAt(
      dense,
      view,
      running ? CLUSTER : CLUSTER.slice(0, 120),
      p,
      0.32 * grow(2 + i) * (running ? 1 + 0.18 * (motion.breath - 0.5) : 1),
      spin * 3,
      t.ink,
      t.alert,
      strength * 0.9,
      0.028,
      () => hot,
      spin / DRIFT,
    );
    if (!running || easeOut(motion.intro * 1.2 - 0.6 - i * 0.12) < 1) return;
    for (const strand of STREAM)
      for (let k = 0; k < STREAM_DOTS; k++) {
        const u = (k / STREAM_DOTS + strand.ph + motion.pulse + i * 0.37) % 1;
        const head = Math.pow(u, 6);
        mark(
          dense.data,
          strandPoint(PLANNER, p, strand, u),
          0.03 + head * 0.06,
          view,
          rgba(t.alert, (0.4 + head * 0.5) * (glow ? 1 : 0.8)),
        );
      }
  });

  const paths = pass();
  dotted(
    paths,
    lifted(YOU_AT, PLANNER, 1.6, 28).slice(1, -1),
    view,
    () => 0.05,
    () => rgba(t.ink, 0.6),
  );
  const bodies = pass();
  target(bodies, view, YOU_AT, 0.13 * grow(0), t.ink, t.ink);
  globe(
    bodies,
    view,
    PLANNER,
    1.05 * grow(1),
    {
      filled: 100,
      ink: t.ink,
      accent: t.ink,
      empty: t.faint,
      ground: t.ground,
      breath: 1,
    },
    spin * 2,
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
          ? t.added
          : t.ink;
    const r = 0.2 * grow(2 + i);
    if (running)
      target(bodies, view, p, r, colour, t.alert, 0.35 + 0.4 * motion.breath);
    else mark(bodies.data, p, r, view, rgba(colour, 1));
    const reveal = easeOut(motion.intro * 1.2 - 0.6 - i * 0.12);
    if (reveal > 0.01) {
      const path = lifted(PLANNER, p, 0.6, 26);
      const shown = path.slice(
        1,
        Math.max(2, Math.round(path.length * reveal)),
      );
      dotted(
        paths,
        shown,
        view,
        () => 0.04,
        () => rgba(colour, worker.state === "done" ? 0.35 : 0.75),
      );
      if (running && reveal >= 1)
        runner(
          paths,
          lifted(PLANNER, p, 0.6, 60),
          (motion.pulse + i * 0.37) % 1,
          t.alert,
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
    picture: { ground: t.ground, passes: [ground, dense, paths, bodies] },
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
