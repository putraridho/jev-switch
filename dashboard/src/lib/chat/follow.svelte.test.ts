import { describe, expect, it } from "vitest";
import { TranscriptFollow } from "./follow.svelte";

/** A 600 px box over 2000 px of content whose scroll position the test moves. */
function box(): HTMLDivElement {
  const el = document.createElement("div");
  let top = 0;
  Object.defineProperty(el, "scrollHeight", { value: 2000 });
  Object.defineProperty(el, "clientHeight", { value: 600 });
  Object.defineProperty(el, "scrollTop", {
    get: () => top,
    set: (v: number) => {
      top = Math.min(Math.max(v, 0), 1400);
    },
  });
  return el;
}

describe("TranscriptFollow", () => {
  it("starts at the latest output and stays there", () => {
    const el = box();
    const follow = new TranscriptFollow(() => el);
    follow.toLatest();
    expect(el.scrollTop).toBe(1400);
    expect(follow.pinned).toBe(true);
  });

  it("lets go when the reader scrolls up, and marks what arrives meanwhile", () => {
    const el = box();
    const follow = new TranscriptFollow(() => el);
    const stop = follow.watch(el, window);
    follow.toLatest();
    follow.noteActivity("1");
    el.dispatchEvent(new WheelEvent("wheel", { deltaY: -50 }));
    el.scrollTop = 900;
    follow.scrolled();
    expect(follow.pinned).toBe(false);
    follow.noteActivity("2");
    expect(follow.unseen).toBe(true);
    el.scrollTop = 1400;
    follow.scrolled();
    expect(follow.pinned).toBe(true);
    expect(follow.unseen).toBe(false);
    stop();
  });

  it("goes back to the latest when layout, not the reader, moved it up", () => {
    const el = box();
    const follow = new TranscriptFollow(() => el);
    follow.toLatest();
    el.scrollTop = 1000;
    follow.scrolled(Date.now() + 10_000);
    expect(follow.pinned).toBe(true);
    expect(el.scrollTop).toBe(1400);
  });

  it("opens another chat at its latest turn", () => {
    const el = box();
    const follow = new TranscriptFollow(() => el);
    follow.pinned = false;
    follow.unseen = true;
    follow.reset();
    expect([follow.pinned, follow.unseen]).toEqual([true, false]);
  });
});
