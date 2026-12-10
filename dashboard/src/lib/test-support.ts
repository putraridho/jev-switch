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
 * stays in the tree unpainted (query it with `hidden: true`). jsdom's default stylesheet
 * hides every popover that is not open, and it never opens one, so a rule shows them
 * all: a hidden element can't take focus. */
export function stubPopover(): void {
  for (const name of ["showPopover", "hidePopover"] as const) {
    if (!(name in HTMLElement.prototype)) {
      Object.defineProperty(HTMLElement.prototype, name, {
        configurable: true,
        value: (): void => undefined,
      });
    }
  }
  if (!document.head.querySelector("style[data-stub-popover]")) {
    const style = document.createElement("style");
    style.setAttribute("data-stub-popover", "");
    style.textContent = "[popover] { display: block; }";
    document.head.append(style);
  }
}
