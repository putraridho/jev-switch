// The routing constellation's model (Chat's right rail, Lunagraph "Flashboard · 3D v2",
// Night instrument): every provider floats in a ring around you as a glowing orb sized by
// how much of its plan is used; every recent turn is a filament of light from you to the
// provider it routed to; while a turn runs a comet travels its arc. Pure: the component
// feeds it state, a camera and the moment, and draws what it returns.

import { planUsage } from "../chat/quota";
import { providerName, providerOrder } from "../copy";
import type { ProviderKey } from "../ipc/bindings/ProviderKey";
import type { Snapshot } from "../ipc/bindings/Snapshot";
import type { ChatMessage } from "../ipc/chat-bindings/ChatMessage";
import type { ChatProviderStatus } from "../ipc/chat-bindings/ChatProviderStatus";
import {
  billboard,
  rgba,
  ribbon,
  softPass,
  type Material,
  type Orb,
  type Picture,
} from "./geometry";
import { clamp, easeOut, mix, spring, type Vec3, type View } from "./math";
import {
  FLOOR,
  comet,
  dial,
  filament,
  glow,
  polarFloor,
  starfield,
  tones,
  youMaterial,
  type Motion,
  type Tag,
  type Tones,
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
/** Samples along an arc. */
const ARC_SAMPLES = 48;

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

/** A provider orb's radius: grows with the plan used. */
export function orbRadius(usedBp: number | null): number {
  return 0.75 + (clamp(usedBp ?? 0, 0, 10000) / 10000) * 1.05;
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
function arc(
  to: Vec3,
  lift: number,
  upTo: number,
  samples = ARC_SAMPLES,
): Vec3[] {
  return [...Array<number>(samples + 1).keys()].map((s) =>
    arcPoint(to, lift, (s / samples) * upTo),
  );
}

/** The picture and its labels: one per provider, keyed by the provider, above its orb or
 * under it when the provider isn't set up (its orb is glass and no filament reaches it). */
export type Scene = { picture: Picture; tags: Tag[] };

/**
 * The night panel for these providers and routes, seen through `view`. Each provider is a
 * glowing orb sized by its plan use and ringed by a gauge filled to it; each recent turn is
 * a filament of light from you, newer ones higher and brighter. `live` is the provider
 * answering now: its orb breathes and a comet runs its arc. `palette` is the panel's own
 * palette (the theme in use).
 */
export function constellation(
  list: readonly Star[],
  routes: readonly ProviderKey[],
  live: ProviderKey | null,
  palette: Palette,
  view: View,
  motion: Motion,
): Scene {
  const t = tones(palette);
  const at = ring(list.length);
  const grown = (i: number): number => spring(motion.intro * 1.4 - i * 0.12);
  const radiusOf = (star: Star, i: number): number =>
    orbRadius(star.usedBp) * grown(i);
  const indexOf = (key: ProviderKey): number =>
    list.findIndex((s) => s.provider === key);

  // The floor: a polar grid, and stars beyond it.
  const grid = softPass("ribbon", false, true);
  polarFloor(grid, t, [3, 5.2, RADIUS, 9.4], RADIUS);
  for (let k = 0; k < 12; k++) {
    const a = (k / 12) * Math.PI * 2;
    ribbon(
      grid.data,
      [
        [Math.cos(a) * 1.2, FLOOR, Math.sin(a) * 1.2],
        [Math.cos(a) * 9.6, FLOOR, Math.sin(a) * 9.6],
      ],
      view,
      () => 0.018,
      (u) => rgba(t.faint, 0.22 * (1 - u)),
    );
  }
  const sky = softPass("dot", true, true);
  starfield(sky, t, view);
  // Drop lines: where each orb stands over the floor.
  const drops = softPass("ribbon", false, true);
  list.forEach((star, i) => {
    const p = at[i];
    if (p === undefined) return;
    ribbon(
      drops.data,
      [
        [p[0], FLOOR, p[2]],
        [p[0], p[1] - radiusOf(star, i), p[2]],
      ],
      view,
      () => 0.02,
      (u) => rgba(t.faint, 0.3 * (1 - u * 0.6)),
    );
  });

  // Orbs, their halos and their gauges.
  const orbs: Orb[] = [
    {
      centre: YOU,
      radius: 0.42 * spring(motion.intro * 1.4),
      material: youMaterial(t),
    },
  ];
  const halos = softPass("glow", true, true);
  const gauges = softPass("ribbon", false, false);
  const tags: Tag[] = list.flatMap((star, i): Tag[] => {
    const p = at[i];
    if (p === undefined) return [];
    const r = radiusOf(star, i);
    const full = orbRadius(star.usedBp);
    if (!star.ready) {
      // Not set up: a glass ghost, barely there.
      orbs.push({ centre: p, radius: r, material: ghost(t) });
      return [
        {
          key: star.provider,
          at: [p[0], p[1] - full - 0.35, p[2]],
          below: true,
        },
      ];
    }
    const tone = star.raised ? t.alert : mix(t.ink, t.warm, 0.12);
    orbs.push({
      centre: p,
      radius: r,
      material: glow(
        tone,
        star.raised ? t.alert : t.warm,
        star.raised ? 0.92 : 0.35,
      ),
    });
    billboard(
      halos.data,
      p,
      r * (star.raised ? 3.4 : 2.6),
      view,
      rgba(star.raised ? t.alert : t.warm, star.raised ? 0.32 : 0.14),
    );
    // The gauge: a faint track and the plan used, filled clockwise from the top.
    const R = r + 0.42;
    const used = clamp(star.usedBp ?? 0, 0, 10000) / 10000;
    const fill = used * easeOut(motion.intro * 1.1 - 0.3 - i * 0.1);
    ribbon(
      gauges.data,
      dial(view, p, R),
      view,
      () => 0.05,
      () => rgba(t.faint, 0.35),
    );
    if (fill > 0.005)
      ribbon(
        gauges.data,
        dial(view, p, R, fill),
        view,
        () => 0.07,
        () => rgba(star.raised ? t.alert : t.ink, 0.95),
      );
    return [
      {
        key: star.provider,
        at: [p[0], p[1] + full + 0.95, p[2]],
        below: false,
      },
    ];
  });
  const li = live === null ? -1 : indexOf(live);
  const liveAt = at[li];
  const liveStar = list[li];
  if (liveAt !== undefined && liveStar !== undefined)
    billboard(
      halos.data,
      liveAt,
      orbRadius(liveStar.usedBp) * (2.8 + motion.breath * 0.8),
      view,
      rgba(t.alert, 0.3 * (0.6 + 0.4 * motion.breath)),
    );

  // Filaments: one per turn, older ones thinner and fainter; the newest draws itself on.
  const lines = softPass("ribbon", false, true);
  const lineGlow = softPass("ribbon", true, true);
  routes.forEach((key, j) => {
    const i = indexOf(key);
    const to = at[i];
    const star = list[i];
    if (to === undefined || star === undefined) return;
    const recency = (j + 1) / routes.length;
    const reveal =
      j === routes.length - 1 ? easeOut(motion.intro * 1.3 - 0.5) : 1;
    if (reveal <= 0.01) return;
    filament(
      lines,
      lineGlow,
      arc(to, arcLift(j), reveal),
      view,
      0.035 + 0.05 * recency,
      star.raised ? t.alert : mix(t.ink, t.warm, 0.2),
      0.18 + 0.55 * recency * recency,
    );
  });

  // The comet: the running turn's pulse.
  const tail = softPass("ribbon", true, true);
  const bloom = softPass("glow", true, false);
  if (liveAt !== undefined)
    comet(
      tail,
      bloom,
      arc(liveAt, arcLift(routes.length), 1, 64),
      motion.pulse,
      t.alert,
      view,
    );

  return {
    picture: {
      ground: t.ground,
      fog: t.ground,
      passes: [
        grid,
        sky,
        drops,
        { kind: "orbs", orbs },
        halos,
        gauges,
        lineGlow,
        lines,
        tail,
        bloom,
      ],
    },
    tags,
  };
}

/** A provider that isn't set up: a glass ghost, barely there. */
function ghost(t: Tones): Material {
  return {
    base: t.faint,
    spec: 0.5,
    gloss: 90,
    rim: 0.9,
    rimColour: t.muted,
    emission: 0,
    ambient: 0.7,
    alpha: 0.4,
  };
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
