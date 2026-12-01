// The queue of messages written while a turn runs (decision 3), kept by the engine.

import { createEngineQueue } from "../chat/queue";
import { chat } from "./chat.svelte";

export const queue = createEngineQueue({
  queued: () => chat.state.queued,
  send: (prompt, attachments) =>
    chat.send(
      prompt,
      attachments.map((a) => a.path),
    ),
  unqueue: (id) => chat.unqueue(id),
});
