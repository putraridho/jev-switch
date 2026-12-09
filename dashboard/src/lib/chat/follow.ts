// Whether the transcript is at its latest output: what decides that the chat follows new
// turns as they arrive, and when the jump-to-latest button shows.

/** How close to the end (px) still counts as being at the latest output. */
export const NEAR_BOTTOM_PX = 48;

/** True when the scrolled box shows its end, within `NEAR_BOTTOM_PX`. */
export function nearBottom(
  scrollHeight: number,
  scrollTop: number,
  clientHeight: number,
): boolean {
  return scrollHeight - scrollTop - clientHeight <= NEAR_BOTTOM_PX;
}

/** How long after the reader's own wheel, key or touch a scroll up counts as theirs (ms). */
export const READER_SCROLL_MS = 600;

/** Whether `key`, pressed in the conversation, scrolls it up. */
export function keyScrollsUp(key: string, shift: boolean): boolean {
  return (
    key === "ArrowUp" ||
    key === "PageUp" ||
    key === "Home" ||
    (key === " " && shift)
  );
}

/** What one scroll of the transcript means for following the latest output. */
export type ScrollMove =
  /** It reached the end: follow from now on. */
  | "at-latest"
  /** The reader scrolled up: stop following. */
  | "reader-up"
  /** Layout moved a followed transcript up (a turn ending, a block shrinking): go back. */
  | "layout-up"
  /** Nothing that changes following. */
  | "none";

/** Where the transcript is after a scroll, and who may have moved it. */
export type ScrollFacts = {
  scrollHeight: number;
  scrollTop: number;
  clientHeight: number;
  /** Where it was after the previous scroll. */
  lastTop: number;
  /** Whether the transcript was following the latest output. */
  pinned: boolean;
  /** Whether the reader's own wheel, key, touch or drag explains the move. */
  byReader: boolean;
};

/** Decides what a scroll means. Only the reader lets go of the end: layout moving the
 * position, in whatever order its events come, never does. */
export function scrollMove(facts: ScrollFacts): ScrollMove {
  if (nearBottom(facts.scrollHeight, facts.scrollTop, facts.clientHeight)) {
    return "at-latest";
  }
  const movedUp = facts.scrollTop < facts.lastTop - 1;
  if (!movedUp) return "none";
  if (facts.byReader) return "reader-up";
  return facts.pinned ? "layout-up" : "none";
}

/** Tracks whether the reader is the one scrolling: just after their own wheel up, key up
 * or touch, or while they hold the pointer down (dragging the scrollbar). */
export class ReaderIntent {
  private upUntil = 0;
  private dragging = false;

  /** The reader asked to scroll up at `now` (ms). */
  up(now: number): void {
    this.upUntil = now + READER_SCROLL_MS;
  }

  /** The reader pressed (`true`) or let go of (`false`) the pointer. */
  hold(down: boolean): void {
    this.dragging = down;
  }

  /** Whether a scroll at `now` (ms) is the reader's. */
  explains(now: number): boolean {
    return this.dragging || now < this.upUntil;
  }

  /** Listens to `box` (and `win` for a release outside it) until the returned stop runs. */
  watch(box: HTMLElement, win: Window): () => void {
    const up = (): void => {
      this.up(Date.now());
    };
    const wheel = (e: WheelEvent): void => {
      if (e.deltaY < 0) up();
    };
    const key = (e: KeyboardEvent): void => {
      if (keyScrollsUp(e.key, e.shiftKey)) up();
    };
    const press = (): void => {
      this.hold(true);
    };
    const release = (): void => {
      this.hold(false);
    };
    box.addEventListener("wheel", wheel, { passive: true });
    box.addEventListener("touchmove", up, { passive: true });
    box.addEventListener("keydown", key);
    box.addEventListener("pointerdown", press);
    // Some engines send only a mousedown (no pointerdown) when the scrollbar is grabbed.
    box.addEventListener("mousedown", press);
    win.addEventListener("pointerup", release);
    win.addEventListener("mouseup", release);
    win.addEventListener("pointercancel", release);
    return () => {
      box.removeEventListener("wheel", wheel);
      box.removeEventListener("touchmove", up);
      box.removeEventListener("keydown", key);
      box.removeEventListener("pointerdown", press);
      box.removeEventListener("mousedown", press);
      win.removeEventListener("pointerup", release);
      win.removeEventListener("mouseup", release);
      win.removeEventListener("pointercancel", release);
    };
  }
}
