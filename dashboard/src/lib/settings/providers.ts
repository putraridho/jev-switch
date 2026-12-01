// What the Providers page says about each provider (Settings v3): a live status mark and
// word, and when it last updated (or why not), from the same snapshot Usage shows.

import { planName, providerName, setupCopy, unavailableCopy } from "../copy";
import { age } from "../format";
import type { HourCycle } from "../ipc/bindings/HourCycle";
import type { ProviderKey } from "../ipc/bindings/ProviderKey";
import type { ProviderView } from "../ipc/bindings/ProviderView";
import type { StatusKind } from "../ui/types";

/** One provider row's status line. */
export type ProviderStatus = {
  kind: StatusKind;
  word: string;
  /** "Updated 1m ago", or what to do. */
  when: string;
  /** The line is a problem the person can fix (it reads in alert red). */
  alert: boolean;
  /** The plan chip ("Max 5x"), when known. */
  plan: string | null;
};

function updated(at: number, now: number, hour: HourCycle): string {
  const said = age(at, now, hour);
  return said === "just now" ? "Updated just now" : `Updated ${said}`;
}

/** The status of one provider; `view` is absent before the first snapshot. */
export function providerStatus(
  provider: ProviderKey,
  view: ProviderView | undefined,
  now: number,
  hour: HourCycle,
): ProviderStatus {
  const usage = view?.usage ?? { state: "pending" };
  const checking = view?.refresh.in_flight === true;
  switch (usage.state) {
    case "pending":
      return {
        kind: "checking",
        word: "Checking…",
        when: "First reading on its way",
        alert: false,
        plan: null,
      };
    case "known":
      return {
        kind: checking ? "checking" : "ok",
        word: checking ? "Checking…" : "Connected",
        when: updated(usage.reading.observed_at, now, hour),
        alert: false,
        plan: usage.reading.plan === null ? null : planName(usage.reading.plan),
      };
    case "stale":
      return {
        kind: checking ? "checking" : "stale",
        word: checking
          ? "Checking…"
          : usage.cause.kind === "failing"
            ? "Can't reach"
            : "Quiet",
        when: `Last data ${age(usage.reading.observed_at, now, hour)}`,
        alert: false,
        plan: usage.reading.plan === null ? null : planName(usage.reading.plan),
      };
    case "unavailable": {
      const copy = unavailableCopy(usage.reason, provider);
      if (usage.reason === "not_installed")
        return {
          kind: "off",
          word: "Not installed",
          when: copy.text,
          alert: false,
          plan: null,
        };
      if (usage.reason === "not_logged_in")
        return {
          kind: "stale",
          word: "Signed out",
          when: copy.text,
          alert: false,
          plan: null,
        };
      return {
        kind: "error",
        word: "Couldn't read",
        when: copy.text,
        alert: true,
        plan: null,
      };
    }
    case "not_configured":
      return {
        kind: "off",
        word: "Not set up",
        when: setupCopy(usage.setup, provider).text,
        alert: false,
        plan: null,
      };
    case "unsupported":
      return {
        kind: "unchecked",
        word: "No source",
        when: "Shows no number rather than a guess",
        alert: false,
        plan: null,
      };
  }
}

/** The first provider that needs attention, for the index summary and the nav mark. */
export function providerProblem(
  statuses: readonly { provider: ProviderKey; status: ProviderStatus }[],
): { provider: ProviderKey; status: ProviderStatus } | null {
  const rank: Partial<Record<StatusKind, number>> = { error: 0, stale: 1 };
  const found = statuses
    .filter((item) => rank[item.status.kind] !== undefined)
    .sort((a, b) => (rank[a.status.kind] ?? 9) - (rank[b.status.kind] ?? 9));
  return found[0] ?? null;
}

/** "Antigravity signed out", "DeepSeek couldn't read". */
export function problemLine(
  provider: ProviderKey,
  status: ProviderStatus,
): string {
  return `${providerName[provider]} ${status.word.toLowerCase()}`;
}
