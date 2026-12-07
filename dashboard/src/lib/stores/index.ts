// Wires the stores to an `IpcClient` (docs/dashboard/DESIGN.md 7.3).

import type { ChatSeed } from "../ipc/chat-fixtures";
import type { IpcClient } from "../ipc/client";
import { initRouter } from "../router.svelte";
import { tray } from "./attachments.svelte";
import { chat, initChat } from "./chat.svelte";
import { initQueries } from "./queries";
import { initSettings } from "./settings.svelte";
import { initWorkspace } from "../workspace/store.svelte";
import { initUpdater } from "./updater.svelte";
import { initUsage } from "./usage.svelte";

export { announce } from "./announce.svelte";
export { tray } from "./attachments.svelte";
export { chat } from "./chat.svelte";
export { queue } from "./queue.svelte";
export { clock } from "./clock.svelte";
export { settings } from "./settings.svelte";
export { queries } from "./queries";
export { updater } from "./updater.svelte";
export { usage } from "./usage.svelte";

/**
 * Subscribes to `snapshot` and `chat_event` BEFORE fetching initial state, loads
 * settings and the navigate listener. Resolves to the function that unsubscribes all.
 */
export async function initStores(
  client: IpcClient,
  seed: ChatSeed | null = null,
): Promise<() => void> {
  initQueries(client);
  initWorkspace(client);
  const unsubscribeUsage = await initUsage(client);
  tray.init(client);
  if (seed !== null) applySeed(seed);
  await initSettings(client);
  const unsubscribeUpdater = await initUpdater(client);
  const unsubscribeRouter = await initRouter(client);
  // Last: the chat's first state waits for the agent to start.
  const unsubscribeChat = await initChat(client);
  return () => {
    unsubscribeUsage();
    unsubscribeChat();
    unsubscribeRouter();
    unsubscribeUpdater();
  };
}

/** Puts a mock chat state's draft and tray chips in place (browser only). */
function applySeed(seed: ChatSeed): void {
  if (seed.draft !== undefined) chat.draft = seed.draft;
  if (seed.tray !== undefined) tray.seed(seed.tray);
}
