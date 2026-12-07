// How the overview places the providers (usage-overview-*.png, CHANGES-usage "States"):
// every provider has ONE place, whatever its state, so a failing or loading provider never
// makes the page reflow. Claude and Codex are the plan meters at the top; the rest sit
// under "Other providers"; providers with no usage source share one quiet block at the end.
// Hidden providers have no place at all. Within a group the order is the fixed provider
// order (the digits 1 to 5 follow it).

import { providerOrder } from "./copy";
import type { ProviderKey } from "./ipc/bindings/ProviderKey";
import type { ProviderView } from "./ipc/bindings/ProviderView";
import type { Snapshot } from "./ipc/bindings/Snapshot";
import type { WindowKind } from "./ipc/bindings/WindowKind";

/** Where a provider sits on the overview. */
export type Place = "meters" | "others";

/** The plan meters, by provider: a property of the provider, never of its state. */
const placeOf: Record<ProviderKey, Place> = {
  claude: "meters",
  codex: "meters",
  deepseek: "others",
  antigravity: "others",
  grok: "others",
};

/** The windows a plan-meter provider shows, drawn empty while there is no reading, so the
 * card keeps its size in every state. */
const expectedWindows: Record<ProviderKey, readonly WindowKind[]> = {
  claude: [{ kind: "five_hour" }, { kind: "seven_day" }],
  codex: [{ kind: "five_hour" }, { kind: "seven_day" }],
  deepseek: [],
  antigravity: [],
  grok: [],
};

/** Where this provider sits. */
export function placeFor(provider: ProviderKey): Place {
  return placeOf[provider];
}

/** The window slots to draw for a provider that has no reading yet. */
export function placeholderWindows(
  provider: ProviderKey,
): readonly WindowKind[] {
  return expectedWindows[provider];
}

/** The overview's three groups, each in the fixed provider order. */
export type Arrangement = {
  /** Claude and Codex: one card (compact) or column (wider) each. */
  meters: ProviderView[];
  /** Balances and the other usage sources. */
  others: ProviderView[];
  /** Providers Flashboard has no source for: one quiet block. */
  unsupported: ProviderView[];
};

/** Splits the shown providers into their places. */
export function arrange(snapshot: Snapshot): Arrangement {
  const order = (item: ProviderView): number =>
    providerOrder.indexOf(item.provider);
  const shown = snapshot.providers
    .filter((item) => item.enabled)
    .sort((a, b) => order(a) - order(b));
  const sourced = shown.filter((item) => item.usage.state !== "unsupported");
  return {
    meters: sourced.filter((item) => placeFor(item.provider) === "meters"),
    others: sourced.filter((item) => placeFor(item.provider) === "others"),
    unsupported: shown.filter((item) => item.usage.state === "unsupported"),
  };
}

/** Nothing to show at all: every provider is hidden. */
export function isEmpty(arrangement: Arrangement): boolean {
  return (
    arrangement.meters.length === 0 &&
    arrangement.others.length === 0 &&
    arrangement.unsupported.length === 0
  );
}

/**
 * Whether every provider Flashboard reads is failing because the computer is offline
 * (system-state-offline-*.png): then one app-wide line says so instead of a line per
 * provider. Providers with nothing to read (no source, not set up, hidden) do not count.
 */
export function allOffline(snapshot: Snapshot | null): boolean {
  const read = (snapshot?.providers ?? []).filter(
    (item) =>
      item.enabled &&
      item.usage.state !== "unsupported" &&
      item.usage.state !== "not_configured",
  );
  return (
    read.length > 0 &&
    read.every(
      (item) =>
        (item.usage.state === "unavailable" &&
          item.usage.reason === "offline") ||
        (item.usage.state === "stale" &&
          item.usage.cause.kind === "failing" &&
          item.usage.cause.reason === "offline"),
    )
  );
}
