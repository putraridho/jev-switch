// Which `IpcClient` the app runs on. Inside Tauri (its IPC bridge is present) it is always
// the real one. Outside Tauri, in a plain browser (`pnpm dev`, the screen tests), the mock
// from `select-mock.ts`, loaded on demand so it is a separate chunk the real app never loads.

import type { ChatSeed } from "./chat-fixtures";
import type { IpcClient } from "./client";
import { createTauriClient } from "./tauri";

/** Whether the page is hosted by Tauri, whose bridge defines this global. */
function insideTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** The client for this page, and (outside Tauri) what the chat state seeds into the UI. */
export async function createClient(): Promise<{
  client: IpcClient;
  seed: ChatSeed | null;
}> {
  if (insideTauri()) return { client: createTauriClient(), seed: null };
  const mock: typeof import("./select-mock") = await import("./select-mock");
  return mock.createMockClientFromHash(window.location.hash);
}
