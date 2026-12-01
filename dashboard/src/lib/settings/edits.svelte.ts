// How a Settings control saves (Settings v3, Autosave): a change applies at once. While it
// is being saved the control shows the new value (a draft); when the save fails the draft
// is dropped, so every control goes back to what is stored (UI-10: a switch, a segmented
// control and a theme tile alike), and the failure is shown: "Not saved" in red where
// "✓ Saved" would be, and an error toast with Retry.

import { settingNotSaved } from "../actions";
import type { Settings } from "../ipc/bindings/Settings";
import type { SettingsPatch } from "../ipc/bindings/SettingsPatch";
import { announce } from "../stores/announce.svelte";
import { settings } from "../stores/settings.svelte";

/** Every value a Settings control shows. */
export type Values = Settings;
/** A change to some of them. */
export type Patch = SettingsPatch;
/** A key a control can change. */
export type Key = keyof Patch;

/** The last save: when it happened (a counter, so the tag replays) and how it went. */
export type SaveStatus = { kind: "saved" | "failed"; n: number };

let draft = $state<Partial<Values>>({});
let status = $state<SaveStatus | null>(null);
let count = 0;

function values(): Values {
  return settings.value;
}

async function write(patch: Patch): Promise<boolean> {
  const result = await settings.update(patch);
  return result.status === "ok";
}

export const edits = {
  /** What a control shows: the value being saved, else the stored one. */
  get<K extends Key>(key: K): Values[K] {
    return draft[key] ?? values()[key];
  },
  /** The stored values (no draft). */
  get stored(): Values {
    return values();
  },
  get status(): SaveStatus | null {
    return status;
  },
  /** Saves `patch`; `false` (and the failure shown) when it could not be saved. */
  async save(patch: Patch): Promise<boolean> {
    draft = { ...draft, ...patch };
    const ok = await write(patch);
    const next: Partial<Values> = { ...draft };
    for (const key of Object.keys(patch)) {
      if (key in next) Reflect.deleteProperty(next, key);
    }
    draft = next;
    count += 1;
    status = { kind: ok ? "saved" : "failed", n: count };
    if (ok) {
      announce.say("Saved", { repeat: true });
    } else {
      settingNotSaved(
        "Couldn't save that setting. It's back to what was saved.",
        () => void edits.save(patch),
      );
    }
    return ok;
  },
  /** Forgets the last save's tag (a new page). */
  clearStatus(): void {
    status = null;
  },
};
