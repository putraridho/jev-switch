import { cleanup, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { afterEach, describe, expect, it } from "vitest";
import DiffCount from "./DiffCount.svelte";
import Keycap from "./Keycap.svelte";
import Panel from "./Panel.svelte";
import SettingRow from "./SettingRow.svelte";
import StatusChip from "./StatusChip.svelte";
import TruncatedText from "./TruncatedText.svelte";
import { splitTail } from "./text";
import type { RowIds } from "./types";

afterEach(cleanup);

describe("Panel", () => {
  it("is a region named by its title, with its purpose and action", () => {
    render(Panel, {
      title: "Theme",
      purpose: "System follows your computer.",
      action: createRawSnippet(() => ({
        render: () => `<button>Reset</button>`,
      })),
      children: createRawSnippet(() => ({ render: () => `<p>Body</p>` })),
    });
    const region = screen.getByRole("region", { name: "Theme" });
    expect(region.textContent).toContain("System follows your computer.");
    expect(
      screen.getByRole("heading", { level: 2, name: "Theme" }),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Reset" })).toBeTruthy();
  });

  it("can sit under a page heading and go without a title", () => {
    render(Panel, {
      level: 3,
      title: "Sub",
      children: createRawSnippet(() => ({ render: () => `<p>x</p>` })),
    });
    expect(screen.getByRole("heading", { level: 3 })).toBeTruthy();
    cleanup();
    render(Panel, {
      children: createRawSnippet(() => ({ render: () => `<p>plain</p>` })),
    });
    expect(screen.queryByRole("heading")).toBeNull();
  });
});

describe("SettingRow", () => {
  const control = createRawSnippet<[RowIds]>((ids) => ({
    render: () =>
      `<input type="checkbox" role="switch" aria-labelledby="${ids().labelId}" aria-describedby="${ids().helperId ?? ""}">`,
  }));

  it("gives its control the label and helper to point at", () => {
    render(SettingRow, {
      label: "Start at login",
      helper: "Waits in the tray.",
      control,
    });
    const input = screen.getByRole("switch", { name: "Start at login" });
    const helper = document.getElementById(
      input.getAttribute("aria-describedby") ?? "",
    );
    expect(helper?.textContent).toBe("Waits in the tray.");
  });

  it("indents and dims a dependent row", () => {
    const view = render(SettingRow, {
      label: "Warning mark",
      dependent: true,
      dimmed: true,
      stack: true,
      meta: createRawSnippet(() => ({ render: () => `<span>✓ Saved</span>` })),
    });
    const row = view.container.querySelector(".fb-setting-row");
    expect(row?.classList.contains("dependent")).toBe(true);
    expect(row?.classList.contains("dimmed")).toBe(true);
    expect(row?.textContent).toContain("✓ Saved");
  });
});

describe("TruncatedText", () => {
  it("keeps the full text in its title", () => {
    render(TruncatedText, { text: "Router weights for refactors" });
    expect(screen.getByTitle("Router weights for refactors")).toBeTruthy();
  });

  it("splits a path so the last folder stays visible", () => {
    expect(splitTail("~/src/jev-switch/dashboard/src/lib/components")).toEqual([
      "~/src/jev-switch/dashboard/src/lib",
      "/components",
    ]);
    expect(splitTail("~/a/b/")).toEqual(["~/a", "/b/"]);
    expect(splitTail("abcdef")).toEqual(["abc", "def"]);
    const view = render(TruncatedText, {
      text: "~/src/lib/components",
      middle: true,
      mono: true,
    });
    expect(view.container.querySelector(".tail")?.textContent).toBe(
      "/components",
    );
  });
});

describe("DiffCount", () => {
  it("draws +N in green and −M with a real minus, and says both", () => {
    const view = render(DiffCount, { added: 42, removed: 7 });
    expect(view.container.querySelector(".added")?.textContent).toBe("+42");
    expect(view.container.querySelector(".removed")?.textContent).toBe("−7");
    expect(
      screen.getByRole("img", { name: "42 lines added, 7 removed" }),
    ).toBeTruthy();
  });

  it("leaves out a zero side unless both are zero", () => {
    const view = render(DiffCount, { added: 0, removed: 3 });
    expect(view.container.querySelector(".added")).toBeNull();
    cleanup();
    const zero = render(DiffCount, { added: 0, removed: 0 });
    expect(zero.container.textContent.trim()).toBe("+0");
  });
});

describe("Keycap", () => {
  it("draws the key and can name it for screen readers", () => {
    render(Keycap, { key: "Ctrl" });
    expect(screen.getByText("Ctrl").tagName).toBe("KBD");
    cleanup();
    render(Keycap, { key: ",", spoken: "comma", dimmed: true });
    const cap = screen.getByText("comma").closest("kbd");
    expect(cap?.classList.contains("dimmed")).toBe(true);
  });
});

describe("StatusChip", () => {
  it("says the status in words; the mark only repeats it", () => {
    const view = render(StatusChip, {
      kind: "ok",
      label: "Connected",
    });
    expect(screen.getByText("Connected")).toBeTruthy();
    expect(
      view.container.querySelector(".mark")?.getAttribute("aria-hidden"),
    ).toBe("true");
    cleanup();
    const checking = render(StatusChip, {
      kind: "checking",
      label: "Checking…",
    });
    expect(checking.container.querySelector(".dots")).toBeTruthy();
  });
});
