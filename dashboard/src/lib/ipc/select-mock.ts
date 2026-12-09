// The mock `IpcClient` for a plain browser (`pnpm dev`, the screen tests): no backend to
// ask, so the app runs on a named mock script from the URL fragment (`#fixture=mixed`,
// default `pending`). The mock never makes a request of any kind. Loaded only outside Tauri
// (`select.ts`), so the shipped app never runs, and never parses, the mock or its fixtures.

import { hashParams } from "../hash";
import {
  chatScenarioFrom,
  withChatScenario,
  type ChatSeed,
} from "./chat-fixtures";
import { fixtureNames, fixtures, type FixtureName } from "./fixtures";
import type { IpcClient } from "./client";
import { createMockClient } from "./mock";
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

/** The mock client the URL fragment names, and what the chat state seeds into the UI. */
export function createMockClientFromHash(hash: string): {
  client: IpcClient;
  seed: ChatSeed | null;
} {
  const base = {
    ...fixtures[fixtureFromHash(hash)],
    workspace: workspaceFixture(workspaceFixtureFromHash(hash)),
  };
  const options = { workspaceDelayMs: 700 };
  const scenario = chatScenarioFrom(hashParams(hash).get("chat"));
  if (scenario === null) {
    return { client: createMockClient(base, options), seed: null };
  }
  const laid = withChatScenario(base, scenario);
  return { client: createMockClient(laid.script, options), seed: laid.seed };
}
