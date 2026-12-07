// The resizable panels' sizes (docs/ui-foundation.md, Splitter). They are stored with the
// settings (`Settings.panels`, so they survive a restart); while a splitter moves the store
// holds the live sizes and writes them once the change settles.

import type { PanelSize } from "../ipc/bindings/PanelSize";
import type { PanelSizes } from "../ipc/bindings/PanelSizes";
import { PERSIST_DELAY_MS, type PanelKey } from "../ui/splitter";
import { settings } from "./settings.svelte";

let live = $state<PanelSizes | null>(null);
let timer: ReturnType<typeof setTimeout> | null = null;
let writes = 0;

/** A write is scheduled (a newer change arrived while this one was saving). */
function pending(): boolean {
  return timer !== null;
}

function current(): PanelSizes {
  return live ?? settings.value.panels;
}

async function write(): Promise<void> {
  timer = null;
  const sent = live;
  if (sent === null) return;
  const n = ++writes;
  const result = await settings.update({ panels: sent });
  // Drop the overlay once the stored value has caught up and nothing newer is pending.
  if (result.status === "ok" && n === writes && !pending()) live = null;
}

export const panels = {
  /** A panel's size: the live one while it changes, else the stored one. */
  get(key: PanelKey): PanelSize {
    return current()[key];
  },
  /** Shows a new size now; `persist` writes it soon (after a drag ends, a key, a reset). */
  set(key: PanelKey, size: PanelSize, persist = true): void {
    live = { ...current(), [key]: size };
    if (persist) panels.persistSoon();
  },
  /** Writes the live sizes after `PERSIST_DELAY_MS`, once for a burst of changes. */
  persistSoon(): void {
    if (timer !== null) clearTimeout(timer);
    timer = setTimeout(() => {
      void write();
    }, PERSIST_DELAY_MS);
  },
  /** Tests: forget the live sizes and any pending write. */
  resetForTests(): void {
    if (timer !== null) clearTimeout(timer);
    timer = null;
    live = null;
    writes = 0;
  },
};
