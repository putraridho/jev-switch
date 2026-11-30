import { cleanup, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { createRawSnippet } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import PreviewTiles from "./PreviewTiles.svelte";
import SegmentedControl from "./SegmentedControl.svelte";
import ThemePreview from "./ThemePreview.svelte";

afterEach(cleanup);

const zooms = [
  { value: "100", label: "100" },
  { value: "125", label: "125" },
  { value: "150", label: "150", short: "1.5×" },
] as const;

describe("SegmentedControl", () => {
  it("is a radio group of native radios (so the arrows move the choice)", async () => {
    const onchange = vi.fn<(value: string) => void>();
    render(SegmentedControl, {
      legend: "Zoom",
      options: zooms,
      value: "100",
      mono: true,
      onchange,
    });
    expect(screen.getByRole("group", { name: "Zoom" })).toBeTruthy();
    expect(screen.getByRole("radio", { name: "100" })).toHaveProperty(
      "checked",
      true,
    );
    await userEvent.click(screen.getByRole("radio", { name: "125" }));
    await userEvent.click(screen.getByRole("radio", { name: "150" }));
    expect(onchange.mock.calls.map((call) => call[0])).toEqual(["125", "150"]);
  });

  it("keeps the long label for screen readers when a short one is drawn", () => {
    render(SegmentedControl, {
      legend: "Zoom",
      options: zooms,
      value: "100",
      onchange: () => undefined,
    });
    expect(screen.getByRole("radio", { name: "150" })).toBeTruthy();
  });

  it("as navigation, marks the current view and reports the chosen one", async () => {
    const onchange = vi.fn<(value: string) => void>();
    render(SegmentedControl, {
      kind: "nav",
      tone: "ink",
      stretch: true,
      legend: "Flashboard",
      options: [
        { value: "overview", label: "Usage" },
        { value: "chat", label: "Chat" },
      ],
      value: "overview",
      onchange,
    });
    expect(screen.getByRole("navigation", { name: "Flashboard" })).toBeTruthy();
    expect(
      screen
        .getByRole("button", { name: "Usage" })
        .getAttribute("aria-current"),
    ).toBe("page");
    await userEvent.click(screen.getByRole("button", { name: "Chat" }));
    expect(onchange).toHaveBeenCalledWith("chat");
  });

  it("does nothing when disabled", async () => {
    const onchange = vi.fn<(value: string) => void>();
    render(SegmentedControl, {
      legend: "Zoom",
      options: zooms,
      value: "100",
      disabled: true,
      onchange,
    });
    await userEvent.click(screen.getByRole("radio", { name: "125" }));
    expect(onchange).not.toHaveBeenCalled();
  });
});

describe("PreviewTiles and ThemePreview", () => {
  const themes = [
    { value: "system", label: "System" },
    { value: "light", label: "Light" },
    { value: "dark", label: "Dark" },
  ] as const;

  it("is a radio group of labelled tiles with a decorative picture", async () => {
    const onchange = vi.fn<(value: string) => void>();
    const view = render(PreviewTiles, {
      legend: "Theme",
      options: themes,
      value: "system",
      preview: createRawSnippet<[string]>((value) => ({
        render: () => `<i data-preview="${value()}"></i>`,
      })),
      onchange,
    });
    expect(screen.getByRole("group", { name: "Theme" })).toBeTruthy();
    await userEvent.click(screen.getByRole("radio", { name: "Dark" }));
    expect(onchange).toHaveBeenCalledWith("dark");
    expect(view.container.querySelectorAll("[data-preview]")).toHaveLength(3);
    expect(
      view.container.querySelector(".picture")?.getAttribute("aria-hidden"),
    ).toBe("true");
  });

  it("draws each theme in its own palette, System split in two", () => {
    const view = render(ThemePreview, { theme: "system" });
    expect(
      [...view.container.querySelectorAll("[data-theme-scope]")].map((node) =>
        node.getAttribute("data-theme-scope"),
      ),
    ).toEqual(["light", "dark"]);
    cleanup();
    const dark = render(ThemePreview, { theme: "dark" });
    expect(dark.container.querySelectorAll("[data-theme-scope]")).toHaveLength(
      1,
    );
  });
});
