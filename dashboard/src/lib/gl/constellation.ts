// The routing constellation's model (Chat's right rail), in the waffle's language: every
// provider floats in a ring around you as a globe of 100 dots, its filled dots the plan
// used (accent past the warning mark), and grows a little as the plan fills; every recent
// turn is a dotted arc from you to the provider it routed to; while a turn runs a dot
// travels its arc. Pure: the component feeds it state, a camera and the moment, and draws
// what it returns.

import { planUsage } from "../chat/quota";
import { providerName, providerOrder } from "../copy";
import type { ProviderKey } from "../ipc/bindings/ProviderKey";
import type { Snapshot } from "../ipc/bindings/Snapshot";
import type { ChatMessage } from "../ipc/chat-bindings/ChatMessage";
import type { ChatProviderStatus } from "../ipc/chat-bindings/ChatProviderStatus";
import { mark, pass, rgba, type Picture } from "./geometry";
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
  dotted,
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
 * globe of 100 dots filled to its plan use; each recent turn is a dotted arc from you,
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

  // Arcs: one per turn, older ones smaller and fainter; the newest draws itself on.
  const arcs = pass();
  routes.forEach((key, j) => {
    const i = indexOf(key);
    const to = at[i];
    const star = list[i];
    if (to === undefined || star === undefined) return;
    const recency = (j + 1) / routes.length;
    const reveal =
      j === routes.length - 1 ? easeOut(motion.intro * 1.3 - 0.5) : 1;
    if (reveal <= 0.01) return;
    const points = arc(
      to,
      arcLift(j),
      reveal,
      Math.max(2, Math.round(ARC_DOTS * reveal)),
    ).slice(1);
    dotted(
      arcs,
      points,
      view,
      () => 0.035 + 0.035 * recency,
      () =>
        rgba(raised(star) ? t.alert : t.ink, 0.15 + 0.6 * recency * recency),
    );
  });
  const li = live === null ? -1 : indexOf(live);
  const liveAt = at[li];
  if (liveAt !== undefined)
    runner(
      arcs,
      arc(liveAt, arcLift(routes.length), 1, 72),
      motion.pulse,
      t.alert,
      view,
    );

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
    picture: { ground: t.ground, passes: [ground, arcs, bodies] },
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
