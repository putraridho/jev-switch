// Small stand-ins for browser APIs jsdom lacks, shared by the component tests.

import { vi } from "vitest";

/** `bind:clientWidth` needs a `ResizeObserver`; this one records what it was asked to watch. */
export function stubResizeObserver(): void {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      readonly watched: Element[] = [];
      observe(target: Element): void {
        this.watched.push(target);
      }
      unobserve(): void {
        this.watched.length = 0;
      }
      disconnect(): void {
        this.watched.length = 0;
      }
    },
  );
}

/** jsdom has no popover API: `showPopover` and `hidePopover` do nothing, so a popover
 * stays in the tree unpainted (query it with `hidden: true`). */
export function stubPopover(): void {
  for (const name of ["showPopover", "hidePopover"] as const) {
    if (!(name in HTMLElement.prototype)) {
      Object.defineProperty(HTMLElement.prototype, name, {
        configurable: true,
        value: (): void => undefined,
      });
    }
  }
}
