import { cleanup, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  vi,
  type Mock,
} from "vitest";
import { fixtures } from "../ipc/fixtures";
import { createMockClient } from "../ipc/mock";
import { panels } from "../stores/panels.svelte";
import { initSettings, settings } from "../stores/settings.svelte";
import { cssVars } from "./css-vars";
import Splitter from "./Splitter.svelte";
import {
  clampWidth,
  COLLAPSE_PAST,
  dragTo,
  keyTo,
  maxNow,
  nextSize,
  panelSpecs,
  PERSIST_DELAY_MS,
  shownWidth,
  type SplitState,
} from "./splitter";

const rail = panelSpecs.chat_rail; // 240..520, collapsible
const detail = panelSpecs.settings_detail; // 300..640, not collapsible
const open = (width: number): SplitState => ({ width, collapsed: false });

afterEach(cleanup);

describe("clamping", () => {
  it("keeps a width inside the panel's limits and the room the window leaves", () => {
    expect(clampWidth(100, 240, 520)).toBe(240);
    expect(clampWidth(900, 240, 520)).toBe(520);
    expect(clampWidth(300.6, 240, 520)).toBe(301);
    expect(maxNow(rail, 10_000)).toBe(520);
    expect(maxNow(rail, 400)).toBe(400);
    // Less room than the minimum: the minimum wins (the chat panel's own floor is the
    // caller's room computation).
    expect(maxNow(rail, 100)).toBe(240);
  });

  it("shows the stored width clamped to the room now, and the default as null", () => {
    expect(shownWidth({ width: null, collapsed: false }, rail, 999)).toBeNull();
    expect(shownWidth({ width: 480, collapsed: false }, rail, 999)).toBe(480);
    expect(shownWidth({ width: 480, collapsed: false }, rail, 300)).toBe(300);
    expect(shownWidth({ width: 100, collapsed: false }, rail, 999)).toBe(240);
  });
});

describe("dragging", () => {
  it("grows a start-side panel to the right and an end-side panel to the left", () => {
    expect(dragTo(open(300), 40, "start", rail, 520)).toEqual(open(340));
    expect(dragTo(open(300), 40, "end", rail, 520)).toEqual(open(260));
    expect(dragTo(open(300), 900, "start", rail, 450)).toEqual(open(450));
  });

  it("stops at the minimum, then folds away once dragged well past it", () => {
    expect(dragTo(open(300), -80, "start", rail, 520)).toEqual(open(240));
    const past = -(300 - rail.min + COLLAPSE_PAST + 1);
    expect(dragTo(open(300), past, "start", rail, 520)).toEqual({
      width: 300,
      collapsed: true,
    });
    // A panel that cannot fold stays at its minimum.
    expect(dragTo(open(400), -900, "end", detail, 640)).toEqual(open(640));
    expect(dragTo(open(400), 900, "end", detail, 640)).toEqual(open(300));
  });

  it("brings a folded panel back when dragged out from the edge", () => {
    const folded = { width: 320, collapsed: true };
    expect(dragTo(folded, 10, "start", rail, 520).collapsed).toBe(true);
    expect(dragTo(folded, 260, "start", rail, 520)).toEqual(open(260));
  });
});

describe("keyboard", () => {
  const key = (
    k: string,
    shiftKey = false,
  ): { key: string; shiftKey: boolean } => ({
    key: k,
    shiftKey,
  });

  it("moves the splitter 16 px, 64 with Shift, in the arrow's direction", () => {
    expect(keyTo(open(300), key("ArrowRight"), "start", rail, 520)).toEqual(
      open(316),
    );
    expect(
      keyTo(open(300), key("ArrowRight", true), "start", rail, 520),
    ).toEqual(open(364));
    // The rail is right of its splitter: → narrows it.
    expect(keyTo(open(300), key("ArrowRight"), "end", rail, 520)).toEqual(
      open(284),
    );
    expect(
      keyTo(open(250), key("ArrowLeft", true), "start", rail, 520),
    ).toEqual(open(240));
  });

  it("goes to the limits with Home and End, folds and restores with Enter", () => {
    expect(keyTo(open(300), key("Home"), "start", rail, 520)).toEqual(
      open(240),
    );
    expect(keyTo(open(300), key("End"), "start", rail, 450)).toEqual(open(450));
    expect(keyTo(open(300), key("Enter"), "start", rail, 520)).toEqual({
      width: 300,
      collapsed: true,
    });
    expect(
      keyTo({ width: 300, collapsed: true }, key("Enter"), "start", rail, 520),
    ).toEqual(open(300));
    expect(keyTo(open(300), key("Enter"), "end", detail, 640)).toBeNull();
    expect(keyTo(open(300), key("a"), "start", rail, 520)).toBeNull();
  });

  it("brings a folded panel back at its minimum with the growing arrow", () => {
    const folded = { width: 400, collapsed: true };
    expect(keyTo(folded, key("ArrowRight"), "start", rail, 520)).toEqual(
      open(240),
    );
    expect(keyTo(folded, key("ArrowLeft"), "start", rail, 520)).toEqual(folded);
  });
});

describe("what is stored", () => {
  it("keeps the stored width (or the default) when a panel folds or comes back", () => {
    const def = { width: null, collapsed: false };
    expect(nextSize(def, 288, { width: 288, collapsed: true })).toEqual({
      width: null,
      collapsed: true,
    });
    expect(nextSize({ width: 300, collapsed: true }, 300, open(300))).toEqual({
      width: 300,
      collapsed: false,
    });
    expect(nextSize(def, 288, open(304))).toEqual({
      width: 304,
      collapsed: false,
    });
  });
});

describe("panels store", () => {
  beforeEach(async () => {
    vi.useFakeTimers();
    panels.resetForTests();
    await initSettings(createMockClient(structuredClone(fixtures.known)));
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("shows a change at once and writes one patch per burst of changes", async () => {
    panels.set("chat_rail", { width: 300, collapsed: false });
    panels.set("chat_rail", { width: 316, collapsed: false });
    panels.set("chat_rail", { width: 332, collapsed: false }, false);
    expect(panels.get("chat_rail").width).toBe(332);
    expect(settings.value.panels.chat_rail.width).toBeNull();
    await vi.advanceTimersByTimeAsync(PERSIST_DELAY_MS + 10);
    expect(settings.value.panels.chat_rail).toEqual({
      width: 332,
      collapsed: false,
    });
    expect(settings.value.panels.chat_sidebar.width).toBeNull();
    expect(panels.get("chat_rail").width).toBe(332);
  });
});

describe("Splitter", () => {
  // jsdom has no pointer capture.
  beforeEach(() => {
    Object.defineProperty(HTMLElement.prototype, "setPointerCapture", {
      configurable: true,
      value: vi.fn(),
    });
  });

  function setup(collapsible = true): {
    onchange: Mock<(next: SplitState, persist: boolean) => void>;
    onreset: Mock<() => void>;
  } {
    const onchange = vi.fn<(next: SplitState, persist: boolean) => void>();
    const onreset = vi.fn<() => void>();
    render(Splitter, {
      label: "Usage panel",
      controls: "rail",
      edge: "end",
      spec: collapsible ? rail : detail,
      max: 480,
      width: 320,
      collapsed: false,
      onchange,
      onreset,
    });
    return { onchange, onreset };
  }

  it("is a focusable vertical window splitter with its value and limits", () => {
    setup();
    const sep = screen.getByRole("separator", { name: "Resize usage panel" });
    expect(sep.tabIndex).toBe(0);
    expect(sep.getAttribute("aria-orientation")).toBe("vertical");
    expect(sep.getAttribute("aria-controls")).toBe("rail");
    expect(sep.getAttribute("aria-valuenow")).toBe("320");
    expect(sep.getAttribute("aria-valuemin")).toBe("0");
    expect(sep.getAttribute("aria-valuemax")).toBe("480");
  });

  it("moves with the keys and persists each step; double-click resets", async () => {
    const mocks = setup(false);
    const sep = screen.getByRole("separator");
    expect(sep.getAttribute("aria-valuemin")).toBe(String(detail.min));
    sep.focus();
    await userEvent.keyboard(
      "{ArrowLeft}{Shift>}{ArrowRight}{/Shift}{End}{Enter}",
    );
    expect(mocks.onchange.mock.calls).toEqual([
      [open(336), true],
      [open(300), true],
      [open(480), true],
    ]);
    await userEvent.dblClick(sep);
    expect(mocks.onreset).toHaveBeenCalledOnce();
  });
});

describe("cssVars", () => {
  it("sets, changes and removes custom properties through the CSSOM", () => {
    const node = document.createElement("div");
    const action = cssVars(node, { "--a": "10px", "--b": undefined });
    expect(node.style.getPropertyValue("--a")).toBe("10px");
    action.update({ "--b": "2px" });
    expect(node.style.getPropertyValue("--a")).toBe("");
    expect(node.style.getPropertyValue("--b")).toBe("2px");
    action.destroy();
    expect(node.style.getPropertyValue("--b")).toBe("");
  });
});
