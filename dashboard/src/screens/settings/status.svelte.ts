// What Settings shows about each page before it is opened: the nav's count or mark, and
// the compact index's one-line summary. Also the diagnostics, read once and shared by
// Startup & tray (is there a tray?), Diagnostics and the nav (the version).

import { clock } from "../../lib/stores/clock.svelte";
import { queries } from "../../lib/stores/queries";
import { settings } from "../../lib/stores/settings.svelte";
import { updater } from "../../lib/stores/updater.svelte";
import { usage } from "../../lib/stores/usage.svelte";
import { providerOrder } from "../../lib/copy";
import type { Diagnostics } from "../../lib/ipc/bindings/Diagnostics";
import type { PageKey } from "../../lib/settings/pages";
import {
  problemLine,
  providerProblem,
  providerStatus,
  type ProviderStatus,
} from "../../lib/settings/providers";
import type { StatusKind } from "../../lib/ui/types";
import { workspace } from "../../lib/workspace/store.svelte";
import type { ProviderKey } from "../../lib/ipc/bindings/ProviderKey";

type DiagState =
  | { state: "loading" }
  | { state: "error" }
  | { state: "ready"; value: Diagnostics };

let diag = $state<DiagState>({ state: "loading" });
let diagStarted = false;

export const diagnostics = {
  get current(): DiagState {
    return diag;
  },
  /** Reads them (again). */
  async load(): Promise<void> {
    diagStarted = true;
    diag = { state: "loading" };
    const result = await queries.diagnostics();
    diag =
      result.status === "ok"
        ? { state: "ready", value: result.value }
        : { state: "error" };
  },
  /** Reads them once. */
  ensure(): void {
    if (!diagStarted) void diagnostics.load();
  },
  /** For tests: forget them. */
  reset(): void {
    diagStarted = false;
    diag = { state: "loading" };
  },
  /** False only when diagnostics say there is no tray. */
  get trayAvailable(): boolean {
    return diag.state !== "ready" || diag.value.tray_available;
  },
};

/** Every provider's status, in the fixed order. */
export function providerStatuses(): {
  provider: ProviderKey;
  status: ProviderStatus;
}[] {
  return providerOrder.map((provider) => ({
    provider,
    status: providerStatus(
      provider,
      usage.snapshot?.providers.find((item) => item.provider === provider),
      clock.now,
    ),
  }));
}

/** A piece of a summary, with an optional status mark before it. */
export type SummaryPart = { mark: StatusKind | null; text: string };

/** What the nav shows at the right of a page: a mark and/or a count. */
export type NavMeta = { mark: StatusKind | null; count: string | null };

function plural(n: number, one: string, many: string): string {
  return `${String(n)} ${n === 1 ? one : many}`;
}

/** The compact index's line for a page. */
export function pageSummary(page: PageKey): SummaryPart[] {
  const s = settings.value;
  switch (page) {
    case "providers": {
      const problem = providerProblem(providerStatuses());
      if (problem !== null)
        return [
          {
            mark: problem.status.kind,
            text: problemLine(problem.provider, problem.status),
          },
        ];
      const shown = providerOrder.length - s.hidden_providers.length;
      return [{ mark: null, text: `${String(shown)} shown on Usage` }];
    }
    case "limits":
      return [
        {
          mark: null,
          text: `Warning ${String(s.warn_bp / 100)}%, critical ${String(s.critical_bp / 100)}%`,
        },
      ];
    case "appearance": {
      const theme = { system: "System", light: "Light", dark: "Dark" }[s.theme];
      return [{ mark: null, text: `${theme}, ${String(s.zoom_pct)}%` }];
    }
    case "startup":
      return [
        {
          mark: null,
          text: `${s.autostart ? "Starts at login" : "Doesn't start at login"}, tray ${s.close_to_tray && diagnostics.trayAvailable ? "on" : "off"}`,
        },
      ];
    case "keyboard":
      return [
        { mark: null, text: `Single keys ${s.shortcuts ? "on" : "off"}` },
      ];
    case "mcp": {
      const list = workspace.mcp.value;
      if (list === null)
        return [{ mark: null, text: "Servers in this folder" }];
      const failed = list.servers.filter((x) => x.health === "failed").length;
      const login = list.servers.filter(
        (x) => x.health === "needs_login",
      ).length;
      const parts: SummaryPart[] = [];
      if (failed > 0)
        parts.push({ mark: "error", text: `${String(failed)} failed` });
      if (login > 0)
        parts.push({
          mark: "stale",
          text: `${plural(login, "needs", "need")} sign-in`,
        });
      return parts.length > 0
        ? parts
        : [
            {
              mark: null,
              text:
                list.servers.length === 0
                  ? "None yet"
                  : plural(list.servers.length, "server", "servers"),
            },
          ];
    }
    case "skills": {
      const list = workspace.skills.value;
      if (list === null) return [{ mark: null, text: "Skills in this folder" }];
      const on = list.skills.filter((x) => x.enabled).length;
      const problems = list.skills.filter((x) => x.problem !== null).length;
      const text =
        list.skills.length === 0
          ? "None yet"
          : `${String(on)} of ${String(list.skills.length)} on${problems > 0 ? ` · ${plural(problems, "problem", "problems")}` : ""}`;
      return [{ mark: null, text }];
    }
    case "permissions": {
      const list = workspace.permissions.value;
      if (list === null) return [{ mark: null, text: "Rules in this folder" }];
      const readonly = list.rules.filter((x) => !x.editable).length;
      const text =
        list.rules.length === 0
          ? "None yet"
          : `${plural(list.rules.length, "rule", "rules")}${readonly > 0 ? `, ${String(readonly)} read only` : ""}`;
      return [{ mark: null, text }];
    }
    case "diagnostics":
      return [
        {
          mark: null,
          text:
            diag.state === "ready"
              ? `Version ${diag.value.app_version}${updater.state.phase === "up_to_date" ? ", up to date" : ""}`
              : "Version and data sources",
        },
      ];
  }
}

/** The nav's mark and count for a page. */
export function navMeta(page: PageKey): NavMeta {
  switch (page) {
    case "providers": {
      const problem = providerProblem(providerStatuses());
      return { mark: problem?.status.kind ?? null, count: null };
    }
    case "mcp": {
      const list = workspace.mcp.value;
      if (list === null) return { mark: null, count: null };
      const failed = list.servers.some((x) => x.health === "failed");
      return {
        mark: failed ? "error" : null,
        count: String(list.servers.length),
      };
    }
    case "skills": {
      const list = workspace.skills.value;
      return {
        mark: null,
        count: list === null ? null : String(list.skills.length),
      };
    }
    case "permissions": {
      const list = workspace.permissions.value;
      return {
        mark: null,
        count: list === null ? null : String(list.rules.length),
      };
    }
    case "diagnostics":
      return {
        mark: null,
        count: diag.state === "ready" ? diag.value.app_version : null,
      };
    default:
      return { mark: null, count: null };
  }
}
