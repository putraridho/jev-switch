// Update state for Flashboard: manual check/install and opt-in background update notice.

import type { Semver } from "../ipc/bindings/Semver";
import type { UpdateInfo } from "../ipc/bindings/UpdateInfo";
import type { IpcClient } from "../ipc/client";

export type UpdateState =
  | { phase: "idle" }
  | { phase: "checking" }
  | { phase: "up_to_date"; version: string; checkedAt: number }
  | { phase: "available"; info: UpdateInfo; version: string }
  | { phase: "installing"; version: string }
  | { phase: "installed"; version: string; restartRequired: boolean }
  | { phase: "error" };

export function formatSemver(v: Semver): string {
  return `${String(v.major)}.${String(v.minor)}.${String(v.patch)}`;
}

let activeClient: IpcClient | null = null;

class UpdaterStore {
  state = $state<UpdateState>({ phase: "idle" });

  setAvailable(info: UpdateInfo): void {
    if (info.available) {
      this.state = {
        phase: "available",
        info,
        version: formatSemver(info.latest),
      };
    }
  }

  async check(): Promise<void> {
    if (
      activeClient === null ||
      this.state.phase === "checking" ||
      this.state.phase === "installing"
    ) {
      return;
    }
    this.state = { phase: "checking" };
    const outcome = await activeClient.checkUpdate();
    if (outcome.status === "error") {
      this.state = { phase: "error" };
      return;
    }
    const info = outcome.value;
    if (info.available) {
      this.state = {
        phase: "available",
        info,
        version: formatSemver(info.latest),
      };
    } else {
      this.state = {
        phase: "up_to_date",
        version: formatSemver(info.current),
        checkedAt: Date.now(),
      };
    }
  }

  async install(): Promise<void> {
    if (activeClient === null || this.state.phase !== "available") return;
    const version = this.state.version;
    this.state = { phase: "installing", version };
    const outcome = await activeClient.installUpdate();
    if (outcome.status === "error") {
      this.state = { phase: "error" };
      return;
    }
    if (outcome.value.updated) {
      this.state = {
        phase: "installed",
        version: formatSemver(outcome.value.version),
        restartRequired: outcome.value.restart_required,
      };
    } else {
      this.state = {
        phase: "up_to_date",
        version: formatSemver(outcome.value.version),
        checkedAt: Date.now(),
      };
    }
  }
}

export const updater = new UpdaterStore();

/** Subscribes to background `update_available` notices and binds `client`. */
export async function initUpdater(client: IpcClient): Promise<() => void> {
  activeClient = client;
  updater.state = { phase: "idle" };
  return client.onUpdateAvailable((info) => {
    updater.setAvailable(info);
  });
}
