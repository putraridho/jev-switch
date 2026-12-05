// The routing constellation's model (Chat's right rail): every provider floats in a ring
// around you, as a sphere sized by how much of its plan is used; every recent turn is an arc
// from you to the provider it routed to, newer arcs higher and darker; while a turn runs a
// pulse travels its arc. Pure: the component feeds it state and draws what it returns.

import { planUsage } from "../chat/quota";
import { providerName, providerOrder } from "../copy";
import type { ProviderKey } from "../ipc/bindings/ProviderKey";
import type { Snapshot } from "../ipc/bindings/Snapshot";
import type { ChatMessage } from "../ipc/chat-bindings/ChatMessage";
import type { ChatProviderStatus } from "../ipc/chat-bindings/ChatProviderStatus";
import {
  emptyFrame,
  polyline,
  sphere,
  sphereRings,
  vertex,
  type Frame,
} from "./geometry";
import { clamp, mix, type Vec3 } from "./math";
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
/** The ring's radius and the arcs' samples. */
const RADIUS = 8;
const SEGMENTS = 32;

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

/** Where each of `n` providers sits: a ring around you, the first at the back. */
export function ring(n: number, radius: number = RADIUS): Vec3[] {
  return [...Array<number>(n).keys()].map((i): Vec3 => {
    const a = (i / n) * Math.PI * 2 + Math.PI;
    return [
      Math.sin(a) * radius,
      1.2 + Math.sin(i * 2.1) * 0.8,
      Math.cos(a) * radius,
    ];
  });
}

/** A provider sphere's diameter: grows with the plan used. */
export function blockSize(usedBp: number | null): number {
  return 1.6 + (clamp(usedBp ?? 0, 0, 10000) / 10000) * 2.8;
}

/** How high the `index`-th arc rises: newer turns arc higher, so they never hide. */
export function arcLift(index: number): number {
  return 3 + index * 0.5;
}

/** A point `u` (0..1) of the way along the arc from you, at the origin, to `to`. */
export function arcPoint(to: Vec3, lift: number, u: number): Vec3 {
  const k = 1 - u;
  return [to[0] * u, 2 * k * u * lift + u * u * to[1], to[2] * u];
}

/** Where labels go, in scene units: above each sphere, and under you. */
export type Anchor = { provider: ProviderKey; at: Vec3 };
export const YOU_ANCHOR: Vec3 = [0, -2.1, 0];

export type Scene = { frame: Frame; anchors: Anchor[] };

/**
 * The picture for these providers and routes. `live` is the provider answering now (or
 * null); `pulse` is how far along its arc the pulse is, 0..1.
 */
export function constellation(
  list: readonly Star[],
  routes: readonly ProviderKey[],
  live: ProviderKey | null,
  palette: Palette,
  pulse: number,
): Scene {
  const frame = emptyFrame();
  frame.pointSize = 7;
  const at = ring(list.length);
  const colourOf = (star: Star): Vec3 =>
    !star.ready ? palette.rule : star.raised ? palette.alert : palette.ink;
  sphere(frame.triangles, [0, 0, 0], 0.75, palette.muted);
  const anchors: Anchor[] = list.flatMap((star, i): Anchor[] => {
    const p = at[i];
    if (p === undefined) return [];
    const size = blockSize(star.usedBp);
    // Not signed in: rings only, no body.
    if (star.ready) sphere(frame.triangles, p, size / 2, colourOf(star));
    else sphereRings(frame.lines, p, size / 2, palette.faint);
    return [
      { provider: star.provider, at: [p[0], p[1] + size / 2 + 1.6, p[2]] },
    ];
  });
  const indexOf = (key: ProviderKey): number =>
    list.findIndex((s) => s.provider === key);
  routes.forEach((key, j) => {
    const i = indexOf(key);
    const to = at[i];
    const star = list[i];
    if (to === undefined || star === undefined) return;
    const recency = (j + 1) / routes.length;
    const colour = mix(palette.rule, colourOf(star), 0.2 + 0.8 * recency);
    polyline(frame.lines, (u) => arcPoint(to, arcLift(j), u), SEGMENTS, colour);
  });
  const li = live === null ? -1 : indexOf(live);
  const target = at[li];
  if (target !== undefined) {
    const lift = arcLift(routes.length);
    polyline(
      frame.lines,
      (u) => arcPoint(target, lift, u),
      SEGMENTS,
      mix(palette.rule, palette.alert, 0.5),
    );
    // The pulse and a short tail fading into the paper.
    for (let k = 6; k >= 0; k--)
      vertex(
        frame.points,
        arcPoint(target, lift, Math.max(0, pulse - k * 0.025)),
        mix(palette.paper, palette.alert, 1 - k / 7),
      );
  }
  return { frame, anchors };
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
