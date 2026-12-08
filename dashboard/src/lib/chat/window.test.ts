import { describe, expect, it } from "vitest";
import {
  EARLIER_STEP,
  OPEN_WINDOW,
  furthestUp,
  showEarlier,
  windowFor,
} from "./window";

describe("transcript window", () => {
  it("draws only the latest entries of a long conversation when it opens", () => {
    const win = windowFor(null, 1, "/s/a.json", 300);
    expect(win.start).toBe(300 - OPEN_WINDOW);
    expect(windowFor(null, 1, "/s/a.json", 4).start).toBe(0);
  });

  it("keeps its start as new turns arrive, so they are added below", () => {
    const opened = windowFor(null, 1, "/s/a.json", 300);
    expect(windowFor(opened, 1, "/s/a.json", 302).start).toBe(opened.start);
  });

  it("starts again from the latest for another session or another chat", () => {
    const back = showEarlier(windowFor(null, 1, "/s/a.json", 300));
    expect(windowFor(back, 1, "/s/b.json", 200).start).toBe(200 - OPEN_WINDOW);
    expect(windowFor(back, 2, "/s/a.json", 300).start).toBe(300 - OPEN_WINDOW);
  });

  it("brings earlier entries back a step at a time, down to the first", () => {
    const opened = windowFor(null, 1, "/s/a.json", 100);
    const back = showEarlier(opened);
    expect(back.start).toBe(100 - OPEN_WINDOW - EARLIER_STEP);
    expect(windowFor(back, 1, "/s/a.json", 100).start).toBe(back.start);
    expect(showEarlier(showEarlier(back)).start).toBe(0);
  });

  it("never leaves the drawn part empty when entries are taken away", () => {
    const opened = windowFor(null, 1, "/s/a.json", 300);
    expect(windowFor(opened, 1, "/s/a.json", 10).start).toBe(0);
  });
});

describe("furthestUp", () => {
  it("takes what the reader asked for only within the same conversation", () => {
    const drawn = windowFor(null, 1, "/s/a.json", 300);
    const asked = showEarlier(drawn);
    expect(furthestUp(drawn, asked)).toBe(asked);
    expect(furthestUp(asked, drawn)).toBe(asked);
    const other = windowFor(null, 1, "/s/b.json", 300);
    expect(furthestUp(other, asked)).toBe(other);
    expect(furthestUp(null, asked)).toBeNull();
    expect(furthestUp(drawn, null)).toBe(drawn);
  });
});
