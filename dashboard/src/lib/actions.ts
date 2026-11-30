// What the user's own actions do, shared by the buttons and the shortcuts, so one action
// has one announcement ("Updated 12:33", DESIGN 9.10).

import { timeOfDay } from "./format";
import type { ProviderKey } from "./ipc/bindings/ProviderKey";
import type { Snapshot } from "./ipc/bindings/Snapshot";
import { toasts } from "./ui/toasts.svelte";
import { announce } from "./stores/announce.svelte";
import { settings } from "./stores/settings.svelte";
import { usage } from "./stores/usage.svelte";

/** When the newest known or stale reading was taken (epoch ms), or `null`. */
export function newestReadingAt(snapshot: Snapshot | null): number | null {
  let at: number | null = null;
  for (const item of snapshot?.providers ?? []) {
    if (item.usage.state !== "known" && item.usage.state !== "stale") continue;
    at = Math.max(at ?? 0, item.usage.reading.observed_at);
  }
  return at;
}

/**
 * Refreshes every provider and says how it went. A failure is also shown, not only
 * announced (UI-10): an error toast with Retry, which the toast host speaks.
 */
export async function refreshAll(): Promise<void> {
  const result = await usage.refresh();
  if (result.status === "ok") {
    announce.say(`Updated ${timeOfDay(Date.now(), settings.value.hour_cycle)}`);
    return;
  }
  const at = newestReadingAt(usage.snapshot);
  toasts.show({
    tone: "error",
    message:
      at === null
        ? "Refresh failed."
        : `Refresh failed. Showing readings from ${timeOfDay(at, settings.value.hour_cycle)}.`,
    action: {
      label: "Retry",
      run: () => {
        void refreshAll();
      },
    },
  });
}

/** Says that a setting could not be saved, on screen and to screen readers (UI-10). */
export function settingNotSaved(message: string, retry?: () => void): void {
  toasts.show({
    tone: "error",
    message,
    ...(retry === undefined ? {} : { action: { label: "Retry", run: retry } }),
  });
}

/** Copies `text` to the clipboard and says so (or says it could not). */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    announce.say("Copied");
    return true;
  } catch {
    announce.say("Couldn't copy");
    return false;
  }
}

/** Asks one provider to check again now, and says what happened. */
export async function retryProvider(
  provider: ProviderKey,
  name: string,
): Promise<void> {
  const result = await usage.refresh({ kind: "provider", provider });
  announce.say(
    result.status === "ok"
      ? `Checking ${name} again`
      : `Couldn't start the check for ${name}`,
  );
}

/** Runs the one small Claude request of the live check, and says what happened. */
export async function checkClaudeNow(): Promise<void> {
  const result = await usage.refresh({
    kind: "live_check",
    provider: "claude",
  });
  announce.say(
    result.status === "ok" ? "Checking Claude now" : "Couldn't start the check",
  );
}
