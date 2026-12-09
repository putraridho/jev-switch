// The transcript following its latest output: pinned while the reader is at the bottom, let
// go when they scroll up to read (with a mark when something new arrives meanwhile), and
// back to the latest when layout, not the reader, moved it. The decisions are in follow.ts;
// this holds the state and talks to the scrolled box.

import { prefersReducedMotion } from "../gl/palette";
import { ReaderIntent, scrollMove } from "./follow";

export class TranscriptFollow {
  /** Following the latest output. */
  pinned = $state(true);
  /** Something arrived while the reader was up the page. */
  unseen = $state(false);
  private lastTop = 0;
  private lastActivity = "";
  private readonly reader = new ReaderIntent();
  private readonly box: () => HTMLElement | null;

  /** Follows the box `box` returns (it may come and go with the view). */
  constructor(box: () => HTMLElement | null) {
    this.box = box;
  }

  /** Scrolls to the latest output and follows it from then on. */
  toLatest(smooth = false): void {
    this.pinned = true;
    this.unseen = false;
    const box = this.box();
    if (box === null) return;
    if (smooth && !prefersReducedMotion()) {
      box.scrollTo({ top: box.scrollHeight, behavior: "smooth" });
    } else {
      box.scrollTop = box.scrollHeight;
    }
    this.lastTop = box.scrollTop;
  }

  /** The box scrolled: reaching the bottom takes hold, the reader scrolling up lets go. */
  scrolled(now: number = Date.now()): void {
    const box = this.box();
    if (box === null) return;
    const top = box.scrollTop;
    const move = scrollMove({
      scrollHeight: box.scrollHeight,
      scrollTop: top,
      clientHeight: box.clientHeight,
      lastTop: this.lastTop,
      pinned: this.pinned,
      byReader: this.reader.explains(now),
    });
    if (move === "layout-up") {
      this.toLatest();
      return;
    }
    if (move === "at-latest") {
      this.pinned = true;
      this.unseen = false;
    } else if (move === "reader-up") {
      this.pinned = false;
    }
    this.lastTop = top;
  }

  /** The conversation changed (`signature` sums it up): marked when the reader is away. */
  noteActivity(signature: string): void {
    if (signature === this.lastActivity) return;
    this.lastActivity = signature;
    if (!this.pinned) this.unseen = true;
  }

  /** Another chat is shown: it opens at its latest turn. */
  reset(): void {
    this.pinned = true;
    this.unseen = false;
  }

  /** Watches `box` for the reader's own scrolling and for anything that changes its height
   * (a turn, streamed text, a late font or picture, the window), which keeps a pinned reader
   * at the bottom. Returns the stop. */
  watch(box: HTMLElement, win: Window): () => void {
    const stopReader = this.reader.watch(box, win);
    if (typeof ResizeObserver === "undefined") return stopReader;
    const resized = new ResizeObserver(() => {
      if (this.pinned) this.toLatest();
    });
    resized.observe(box);
    const flow = box.firstElementChild;
    if (flow !== null) resized.observe(flow);
    return () => {
      stopReader();
      resized.disconnect();
    };
  }
}
