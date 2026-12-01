let current = $state("");
let queued: string[] = [];
const recent: Record<string, number> = {};
let timer: ReturnType<typeof setTimeout> | null = null;

export const announce = {
  get current(): string {
    return current;
  },
  /** Queues `message`; the same sentence within 60 s is dropped unless `repeat` (each
      "Saved" of Settings is spoken, UI-23). */
  say(message: string, options: { repeat?: boolean } = {}): void {
    const now = Date.now();
    const last = recent[message];
    if (options.repeat !== true && last !== undefined && now - last < 60_000)
      return;
    recent[message] = now;
    queued.push(message);
    timer ??= setTimeout(() => {
      const text = queued.join(". ");
      queued = [];
      timer = null;
      if (text !== current) {
        current = text;
        return;
      }
      // The same words again: clear first, so the live region sees a change.
      current = "";
      setTimeout(() => {
        current = text;
      }, 100);
    }, 2_000);
  },
};
