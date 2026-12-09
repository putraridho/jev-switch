import { describe, expect, it } from "vitest";
import {
  NEAR_BOTTOM_PX,
  READER_SCROLL_MS,
  ReaderIntent,
  keyScrollsUp,
  nearBottom,
  scrollMove,
  type ScrollFacts,
} from "./follow";

describe("nearBottom", () => {
  it("counts the end, and a little above it, as the latest output", () => {
    expect(nearBottom(2000, 1400, 600)).toBe(true);
    expect(nearBottom(2000, 1400 - NEAR_BOTTOM_PX, 600)).toBe(true);
    expect(nearBottom(2000, 1400 - NEAR_BOTTOM_PX - 1, 600)).toBe(false);
  });

  it("is at the latest output when nothing scrolls", () => {
    expect(nearBottom(400, 0, 600)).toBe(true);
  });
});

describe("keyScrollsUp", () => {
  it("knows the keys that read back up the conversation", () => {
    for (const key of ["ArrowUp", "PageUp", "Home"]) {
      expect(keyScrollsUp(key, false)).toBe(true);
    }
    expect(keyScrollsUp(" ", true)).toBe(true);
    expect(keyScrollsUp(" ", false)).toBe(false);
    expect(keyScrollsUp("ArrowDown", false)).toBe(false);
    expect(keyScrollsUp("End", false)).toBe(false);
  });
});

/** A transcript 600px tall over 2000px of content, scrolled up from 1400 to 1000. */
function facts(over: Partial<ScrollFacts>): ScrollFacts {
  return {
    scrollHeight: 2000,
    scrollTop: 1000,
    clientHeight: 600,
    lastTop: 1400,
    pinned: true,
    byReader: false,
    ...over,
  };
}

describe("scrollMove", () => {
  it("follows again once the end is reached, whoever scrolled", () => {
    expect(scrollMove(facts({ scrollTop: 1400, pinned: false }))).toBe(
      "at-latest",
    );
    expect(scrollMove(facts({ scrollTop: 1400, byReader: true }))).toBe(
      "at-latest",
    );
  });

  it("lets go only when the reader scrolled up", () => {
    expect(scrollMove(facts({ byReader: true }))).toBe("reader-up");
  });

  it("sends a followed transcript back when layout moved it up", () => {
    expect(scrollMove(facts({}))).toBe("layout-up");
  });

  it("leaves a reader who is already up the page alone", () => {
    expect(scrollMove(facts({ pinned: false }))).toBe("none");
    expect(scrollMove(facts({ lastTop: 1000, byReader: true }))).toBe("none");
  });
});

describe("ReaderIntent", () => {
  it("counts a scroll as the reader's for a moment after they ask", () => {
    const reader = new ReaderIntent();
    expect(reader.explains(0)).toBe(false);
    reader.up(100);
    expect(reader.explains(100 + READER_SCROLL_MS - 1)).toBe(true);
    expect(reader.explains(100 + READER_SCROLL_MS)).toBe(false);
  });

  it("counts every scroll during a scrollbar drag, reported by mouse or pointer", () => {
    const reader = new ReaderIntent();
    const box = document.createElement("div");
    const stop = reader.watch(box, window);
    box.dispatchEvent(new MouseEvent("mousedown"));
    expect(reader.explains(0)).toBe(true);
    window.dispatchEvent(new MouseEvent("mouseup"));
    expect(reader.explains(0)).toBe(false);
    stop();
    box.dispatchEvent(new MouseEvent("mousedown"));
    expect(reader.explains(0)).toBe(false);
  });

  it("hears a wheel up and the keys that read back up", () => {
    const reader = new ReaderIntent();
    const box = document.createElement("div");
    const stop = reader.watch(box, window);
    box.dispatchEvent(new WheelEvent("wheel", { deltaY: 40 }));
    expect(reader.explains(Date.now())).toBe(false);
    box.dispatchEvent(new WheelEvent("wheel", { deltaY: -40 }));
    expect(reader.explains(Date.now())).toBe(true);
    stop();
    const other = new ReaderIntent();
    const stopOther = other.watch(box, window);
    box.dispatchEvent(new KeyboardEvent("keydown", { key: "PageUp" }));
    expect(other.explains(Date.now())).toBe(true);
    stopOther();
  });
});
