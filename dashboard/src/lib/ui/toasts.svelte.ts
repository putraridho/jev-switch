// The toast queue (states-toasts-wideplus.png). A toast reports the result of something
// the user did elsewhere on screen, or a failure that would otherwise reach only the live
// region (UI-10). Errors about the thing in view stay inline (role="alert") instead.
//
// - At most three show; the newest is at the bottom and the oldest goes first.
// - Info and success leave after 5 s (the timer pauses on hover and focus); errors stay
//   until closed. Each may carry one action (Retry, Undo).
// - Dismissing fades a toast out for `--duration-exit` (at once with reduced motion).
// - `ToastHost` (mounted once in App.svelte) draws them and speaks them: polite for info
//   and success, assertive for errors.

/** What a toast reports. */
export type ToastTone = "info" | "success" | "error";

/** The one action a toast may offer. */
export type ToastAction = { label: string; run: () => void };

/** What a caller passes to `toasts.show`. */
export type ToastInput = {
  message: string;
  tone?: ToastTone;
  action?: ToastAction;
  /** Overrides the default: 5000 ms, or `null` (stay until closed) for errors. */
  durationMs?: number | null;
};

/** A toast on screen. */
export type Toast = {
  id: number;
  /** Fading out; removed once `--duration-exit` has passed. */
  leaving: boolean;
  message: string;
  tone: ToastTone;
  action: ToastAction | null;
  durationMs: number | null;
};

/** How many toasts show at once. */
export const MAX_TOASTS = 3;
/** How long info and success toasts stay. */
export const TOAST_MS = 5000;

import { tokenMs } from "./motion";

let items = $state<Toast[]>([]);
let next = 1;

export const toasts = {
  /** The toasts on screen, oldest first. */
  get items(): readonly Toast[] {
    return items;
  },
  /** Shows a toast and returns its id. */
  show(input: ToastInput): number {
    const tone = input.tone ?? "info";
    const toast: Toast = {
      id: next,
      leaving: false,
      message: input.message,
      tone,
      action: input.action ?? null,
      durationMs:
        input.durationMs !== undefined
          ? input.durationMs
          : tone === "error"
            ? null
            : TOAST_MS,
    };
    next += 1;
    items = [...items, toast].slice(-MAX_TOASTS);
    return toast.id;
  },
  /** Fades one toast out and removes it; nothing happens for an id that is gone. */
  dismiss(id: number): void {
    const ms = tokenMs("--duration-exit");
    if (ms <= 0) {
      items = items.filter((toast) => toast.id !== id);
      return;
    }
    items = items.map((toast) =>
      toast.id === id ? { ...toast, leaving: true } : toast,
    );
    setTimeout(() => {
      items = items.filter((toast) => toast.id !== id);
    }, ms);
  },
  /** Removes every toast (tests, and leaving a context that owns them). */
  clear(): void {
    items = [];
  },
};
