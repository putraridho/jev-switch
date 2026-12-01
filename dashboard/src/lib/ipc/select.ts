// Which `IpcClient` the app runs on. Inside Tauri (its IPC bridge is present) it is always
// the real one. Outside Tauri, in a plain browser (`pnpm dev`, the screen tests), there is no
// backend to ask, so the app runs on a named mock script from the URL fragment
// (`#fixture=mixed`, default `pending`). The mock never makes a request of any kind.

import { hashParams } from "../hash";
import { fixtureNames, fixtures, type FixtureName } from "./fixtures";
import type { IpcClient } from "./client";
import { createMockClient } from "./mock";
import { createTauriClient } from "./tauri";
import {
  workspaceFixture,
  workspaceFixtureNames,
  type WorkspaceFixtureName,
} from "../workspace/fixtures";

/** The workspace state the fragment names (`#workspace=empty`), or `full`. */
export function workspaceFixtureFromHash(hash: string): WorkspaceFixtureName {
  const wanted = hashParams(hash).get("workspace");
  return workspaceFixtureNames.find((name) => name === wanted) ?? "full";
}

/** The fixture the fragment names, or `pending`. */
export function fixtureFromHash(hash: string): FixtureName {
  const wanted = hashParams(hash).get("fixture");
  return fixtureNames.find((name) => name === wanted) ?? "pending";
}

/** Whether the page is hosted by Tauri, whose bridge defines this global. */
function insideTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** The client for this page. */
export function createClient(): IpcClient {
  return insideTauri()
    ? createTauriClient()
    : createMockClient(
        {
          ...fixtures[fixtureFromHash(window.location.hash)],
          workspace: workspaceFixture(
            workspaceFixtureFromHash(window.location.hash),
          ),
        },
        { workspaceDelayMs: 700 },
      );
}
