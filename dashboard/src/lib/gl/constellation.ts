// The routing constellation's model (Chat's right rail), in the waffle's language: every
// provider floats in a ring around you as a globe of 100 dots, its filled dots the plan
// used (accent past the warning mark), and grows a little as the plan fills, inside a swarm
// that is denser the more it is used and routed to; every recent turn is a sheaf of dotted
// strands from you to the provider it routed to; while a turn runs a dense accent stream
// launches from you and pours into the provider answering. Around it all, a deep field of
// dust and faint filaments from you (DESIGN: Flashboard 3D, locked 8 Dec 2026). Pure: the
// component feeds it state, a camera and the moment, and draws what it returns.

import { planUsage } from "../chat/quota";
import { providerName, providerOrder } from "../copy";
import type { ProviderKey } from "../ipc/bindings/ProviderKey";
import type { Snapshot } from "../ipc/bindings/Snapshot";
import type { ChatMessage } from "../ipc/chat-bindings/ChatMessage";
import type { ChatProviderStatus } from "../ipc/chat-bindings/ChatProviderStatus";
import {
  FIELD,
  dustField,
  glows,
  sheaf,
  shell,
  strandPoint,
  swarmAt,
  type Strand,
} from "./dust";
import { mark, pass, rgba, type Pass, type Picture } from "./geometry";
import {
  clamp,
  easeOut,
  spring,
  sub,
  dot,
  normalize,
  type Vec3,
  type View,
} from "./math";
import {
  FLOOR,
  WARN_DOT,
  floorDots,
  ghostGlobe,
  globe,
  runner,
  target,
  tones,
  type Motion,
  type Tag,
} from "./night";
import type { Palette } from "./palette";

/** One provider in the scene. */
export type Star = {
  provider: ProviderKey;
  /** Its fullest window in basis points; null with no reading. */
  usedBp: number | null;
  ready: boolean;
  /** Past the warning mark on a current reading: drawn in the alert colour. */
  raised: boolean;
};

/** How many recent turns the scene draws. */
export const RECENT_TURNS = 12;

/** The providers Chat knows, in the fixed provider order. */
export function stars(
  providers: readonly ChatProviderStatus[],
  snapshot: Snapshot | null,
): Star[] {
  return providerOrder.flatMap((key) => {
    const status = providers.find((p) => p.provider === key);
    if (status === undefined) return [];
    const usage = planUsage(snapshot, key);
    return [
      {
        provider: key,
        usedBp: usage?.meter.used_bp ?? null,
        ready: status.ready,
        raised:
          usage !== null &&
          !usage.stale &&
          (usage.meter.severity === "warn" ||
            usage.meter.severity === "critical"),
      },
    ];
  });
}

/** The providers the last `max` answered turns routed to, oldest first. */
export function recentRoutes(
  messages: readonly ChatMessage[],
  max: number = RECENT_TURNS,
): ProviderKey[] {
  return messages
    .flatMap((m) =>
      m.role === "assistant" && m.provider !== null ? [m.provider] : [],
    )
    .slice(-max);
}

/** Turns per provider, most first (ties keep the provider order). */
export function routeCounts(
  routes: readonly ProviderKey[],
): { provider: ProviderKey; count: number }[] {
  return providerOrder
    .map((provider) => ({
      provider,
      count: routes.filter((r) => r === provider).length,
    }))
    .filter((c) => c.count > 0)
    .sort((a, b) => b.count - a.count);
}

/** The ring's radius. */
const RADIUS = 7.2;
/** Where you sit: a small orb at the centre, a little above the floor. */
export const YOU: Vec3 = [0, 0.6, 0];
/** Where the "you" label goes, under the floor at the centre. */
export const YOU_ANCHOR: Vec3 = [0, FLOOR - 0.2, 0];
/** Dots along an arc. */
const ARC_DOTS = 34;

/** The yaw the camera starts at: the ring is laid out so no provider sits between you
 * and it. */
export const FACING = 0.42;
/** A small turn off the symmetric layout, so no arc runs straight up the view. Under half
 * the spacing of six providers, so the front stays clear. */
const SKEW = 0.3;

/** Where each of `n` providers sits: a ring around you at gently varied heights, the first
 * at the back, spaced so the front (toward the camera at `FACING`) falls between two. */
export function ring(n: number, radius: number = RADIUS): Vec3[] {
  const gap = n % 2 === 0 ? Math.PI / n : 0;
  return [...Array<number>(n).keys()].map((i): Vec3 => {
    const a = FACING + Math.PI + gap + SKEW + (i / n) * Math.PI * 2;
    return [
      Math.sin(a) * radius,
      1.8 + Math.sin(i * 2.4 + 0.6) * 0.9,
      Math.cos(a) * radius,
    ];
  });
}

/** A provider globe's radius: grows with the plan used. */
export function orbRadius(usedBp: number | null): number {
  return 0.95 + (clamp(usedBp ?? 0, 0, 10000) / 10000) * 0.75;
}

/** A globe's filled dots for a plan used in basis points: one dot per percent, rounded
 * the way the waffle rounds its cells. */
export function filledDots(usedBp: number | null): number {
  return Math.round(clamp(usedBp ?? 0, 0, 10000) / 100);
}

/** How fast the globes turn while the panel moves, in radians per second. */
const SPIN = 0.3;

/** Faint dotted filaments from you out into the field. */
const FILAMENTS = FIELD.slice(0, 80).map((s) => s.p);
/** Dots along a filament, a strand and the live stream. */
const FILAMENT_DOTS = 30;
const STRAND_DOTS = 40;
const STREAM_DOTS = 45;
/** The swarm every provider draws from (each takes as many as its use and turns earn). */
const SWARM = shell(11, 900);
/** The live turn's stream. */
const STREAM = sheaf(13, 60, 3.0 + RECENT_TURNS * 0.32, 0.9, 0.35);

/** How many swarm specks a provider shows: more the more it is used and routed to. */
export function swarmSize(star: Star, turns: number): number {
  if (!star.ready) return 60;
  return Math.min(
    SWARM.length,
    300 + turns * 60 + Math.round(clamp(star.usedBp ?? 0, 0, 10000) / 100) * 3,
  );
}

/** The strands of the `index`-th recent turn's sheaf: newer turns carry more. */
function turnSheaf(index: number, count: number, spread: number): Strand[] {
  const recency = (index + 1) / Math.max(1, count);
  return sheaf(
    101 + index * 17,
    6 + Math.round(recency * 10),
    3.0 + index * 0.32,
    0.55,
    spread,
  );
}

/** The field behind everything: twinkling dust, a few grains warm, and the filaments. */
function field(
  out: Pass,
  view: View,
  t: ReturnType<typeof tones>,
  glow: boolean,
  fadeIn: number,
  elapsed: number,
): void {
  dustField(
    out,
    view,
    FIELD,
    t.ink,
    t.alert,
    (glow ? 0.85 : 0.5) * fadeIn,
    elapsed,
  );
  const thread = (glow ? 0.3 : 0.16) * fadeIn;
  for (const end of FILAMENTS)
    for (let k = 1; k <= FILAMENT_DOTS; k++) {
      const u = k / FILAMENT_DOTS;
      const p: Vec3 = [
        YOU[0] + (end[0] - YOU[0]) * u,
        YOU[1] + (end[1] - YOU[1]) * u,
        YOU[2] + (end[2] - YOU[2]) * u,
      ];
      mark(out.data, p, 0.022, view, rgba(t.ink, thread * (1 - u * 0.75)));
    }
}

/** How high the `index`-th arc rises: newer turns arc higher, so they never hide. */
export function arcLift(index: number): number {
  return 3.2 + index * 0.42;
}

/** A point `u` (0..1) of the way along the arc from you to `to`. */
export function arcPoint(to: Vec3, lift: number, u: number): Vec3 {
  const k = 1 - u;
  return [
    to[0] * u,
    YOU[1] * k * k + 2 * k * u * lift + u * u * to[1],
    to[2] * u,
  ];
}

/** The arc to `to` sampled from you up to `upTo` (0..1) of the way. */
function arc(to: Vec3, lift: number, upTo: number, samples = ARC_DOTS): Vec3[] {
  return [...Array<number>(samples + 1).keys()].map((s) =>
    arcPoint(to, lift, (s / samples) * upTo),
  );
}

/** The picture and its labels: one per provider, keyed by the provider, above its globe,
 * or under it when the provider isn't set up (a see-through globe no arc reaches). */
export type Scene = { picture: Picture; tags: Tag[] };

/**
 * The night panel for these providers and routes, seen through `view`. Each provider is a
 * globe of 100 dots filled to its plan use in a swarm; each recent turn is a sheaf of strands from you,
 * newer ones higher and darker. `live` is the provider answering now: its accent dots
 * breathe and a dot runs its arc. `palette` is the panel's own palette (the theme in use);
 * `elapsed` (seconds) turns the globes, held still under reduced motion.
 */
export function constellation(
  list: readonly Star[],
  routes: readonly ProviderKey[],
  live: ProviderKey | null,
  palette: Palette,
  view: View,
  motion: Motion,
  elapsed = 0,
): Scene {
  const t = tones(palette);
  const at = ring(list.length);
  const grown = (i: number): number => spring(motion.intro * 1.4 - i * 0.12);
  const indexOf = (key: ProviderKey): number =>
    list.findIndex((s) => s.provider === key);
  const raised = (star: Star): boolean => star.raised;

  // The floor and the drop from each globe to it.
  const ground = pass();
  floorDots(ground, view, t, [3, 5.2, RADIUS, 9.4], RADIUS);
  list.forEach((star, i) => {
    const p = at[i];
    if (p === undefined) return;
    const bottom = p[1] - orbRadius(star.usedBp) * grown(i) - 0.2;
    for (let y = FLOOR + 0.28; y < bottom; y += 0.28)
      mark(ground.data, [p[0], y, p[2]], 0.026, view, rgba(t.faint, 0.5));
    mark(
      ground.data,
      [p[0], FLOOR, p[2]],
      0.09,
      view,
      rgba(t.faint, 0.55),
      true,
    );
  });

  // The deep field, then each provider's swarm, far to near. On a dark desk these add up.
  const glow = glows(palette);
  const li = live === null ? -1 : indexOf(live);
  const dim = li === -1 ? 1 : 0.6;
  const swarms = pass(glow);
  field(swarms, view, t, glow, easeOut(motion.intro * 1.2), elapsed);
  list.forEach((star, i) => {
    const p = at[i];
    if (p === undefined) return;
    const hot = i === li;
    const turns = routes.filter((r) => r === star.provider).length;
    const grow = hot ? 1 + 0.12 * (motion.breath - 0.5) : 1;
    swarmAt(
      swarms,
      view,
      SWARM.slice(0, swarmSize(star, turns)),
      p,
      orbRadius(star.usedBp) * grown(i) * grow,
      elapsed * SPIN + i * 1.3,
      t.ink,
      t.alert,
      (glow ? 0.75 : 0.45) * (star.ready ? (hot ? 1 : dim + 0.15) : 0.5),
      0.03,
      (s) => (hot && s.ph < 2.6) || (raised(star) && s.ph < 1.2),
      elapsed,
    );
  });

  // Sheaves: one per turn, newer ones fuller and stronger, drifting toward the provider;
  // the newest draws itself on.
  const arcs = pass(glow);
  routes.forEach((key, j) => {
    const i = indexOf(key);
    const to = at[i];
    const star = list[i];
    if (to === undefined || star === undefined) return;
    const recency = (j + 1) / routes.length;
    const reveal =
      j === routes.length - 1 ? easeOut(motion.intro * 1.3 - 0.5) : 1;
    if (reveal <= 0.01) return;
    const base =
      (0.14 + 0.55 * recency) * (i === li ? 1 : dim) * (glow ? 1 : 0.9);
    const colour = raised(star) ? t.alert : t.ink;
    for (const strand of turnSheaf(
      j,
      routes.length,
      orbRadius(star.usedBp) * 0.35,
    ))
      for (let k = 0; k < STRAND_DOTS; k++) {
        const flow =
          (k / STRAND_DOTS + strand.ph + elapsed * strand.speed * 0.25) % 1;
        const u = (1 - Math.pow(1 - flow, 1.7)) * reveal;
        mark(
          arcs.data,
          strandPoint(YOU, to, strand, u),
          0.03 + 0.02 * recency,
          view,
          rgba(colour, base * (0.4 + 0.6 * Math.sin(Math.PI * u) ** 0.3)),
        );
      }
  });
  // The live turn: a dense accent stream, launched from you, then pouring in.
  const liveAt = at[li];
  if (liveAt !== undefined) {
    const launch = easeOut(clamp(motion.intro / 1.4, 0, 1));
    for (const strand of STREAM) {
      const reach = Math.min(1, launch * (1.1 - strand.ph * 0.25));
      for (let k = 0; k < STREAM_DOTS; k++) {
        const u =
          ((k / STREAM_DOTS + strand.ph + elapsed * (strand.speed + 0.17)) %
            1) *
          reach;
        const head = Math.pow(u / Math.max(reach, 0.001), 6);
        mark(
          arcs.data,
          strandPoint(YOU, liveAt, strand, u),
          0.035 + head * 0.07,
          view,
          rgba(t.alert, 0.45 + head * 0.5),
        );
      }
    }
    runner(
      arcs,
      arc(liveAt, arcLift(routes.length), 1, 72),
      motion.pulse,
      t.alert,
      view,
    );
  }

  // Globes and you, far to near, so nearer dots cover farther ones.
  const bodies = pass();
  const toEye = (p: Vec3): number =>
    dot(normalize(view.eye), normalize(sub(p, [0, 0, 0])));
  const order = [...list.keys()].sort(
    (a, b) => toEye(at[a] ?? YOU) - toEye(at[b] ?? YOU),
  );
  const drawYou = (): void => {
    target(bodies, view, YOU, 0.13 * spring(motion.intro * 1.4), t.ink, t.ink);
  };
  // You stand at the centre: drawn just before the first globe nearer the camera.
  const youBefore = order.findIndex((i) => toEye(at[i] ?? YOU) > 0);
  const tagOf = new Map<number, Tag>();
  order.forEach((i, k) => {
    if (k === youBefore) drawYou();
    const star = list[i];
    const p = at[i];
    if (star === undefined || p === undefined) return;
    const r = orbRadius(star.usedBp) * grown(i);
    const full = orbRadius(star.usedBp);
    const spin = elapsed * SPIN + i * 1.3;
    if (!star.ready) {
      ghostGlobe(bodies, view, p, r, t.faint, spin);
      tagOf.set(i, {
        key: star.provider,
        at: [p[0], p[1] - full - 0.35, p[2]],
        below: true,
      });
      return;
    }
    const fill = easeOut(motion.intro * 1.1 - 0.3 - i * 0.1);
    globe(
      bodies,
      view,
      p,
      r,
      {
        filled: Math.round(filledDots(star.usedBp) * fill),
        ink: t.ink,
        accent: t.alert,
        empty: t.faint,
        ground: t.ground,
        breath: li === i ? motion.breath : 1,
      },
      spin,
    );
    tagOf.set(i, {
      key: star.provider,
      at: [p[0], p[1] + full + 0.5, p[2]],
      below: false,
      flip: [p[0], p[1] - full - 0.35, p[2]],
    });
  });
  if (youBefore === -1) drawYou();
  // The labels keep the fixed provider order.
  const tags = list.flatMap((_, i): Tag[] => {
    const tag = tagOf.get(i);
    return tag === undefined ? [] : [tag];
  });

  return {
    picture: { ground: t.ground, passes: [ground, swarms, arcs, bodies] },
    tags,
  };
}

/** The dots past the warning mark a provider shows, for a test or a screen reader. */
export function accentDots(usedBp: number | null): number {
  return Math.max(0, filledDots(usedBp) - WARN_DOT);
}

/** What the scene says, for a screen reader. */
export function routingSummary(
  routes: readonly ProviderKey[],
  live: ProviderKey | null,
): string {
  if (routes.length === 0 && live === null)
    return "Routing: no turns yet in this session.";
  const counts = routeCounts(routes)
    .map((c) => `${String(c.count)} to ${providerName[c.provider]}`)
    .join(", ");
  const turns = routes.length === 1 ? "turn" : "turns";
  const now = live === null ? "" : ` ${providerName[live]} is answering now.`;
  return routes.length === 0
    ? `Routing:${now}`
    : `Routing: last ${String(routes.length)} ${turns}, ${counts}.${now}`;
}
