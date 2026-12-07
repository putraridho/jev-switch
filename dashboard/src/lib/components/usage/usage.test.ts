import { cleanup, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import type { ProviderView } from "../../ipc/bindings/ProviderView";
import { fixtures, type FixtureName } from "../../ipc/fixtures";
import OtherProvider from "./OtherProvider.svelte";
import PlanProvider from "./PlanProvider.svelte";

function view(fixture: FixtureName, key: ProviderView["provider"]) {
  const found = fixtures[fixture].snapshot.providers.find(
    (p) => p.provider === key,
  );
  if (found === undefined) throw new Error("fixture provider missing");
  return found;
}

afterEach(() => {
  cleanup();
});

describe("PlanProvider", () => {
  it("keeps both window slots, empty, when the provider can't be read", () => {
    render(PlanProvider, {
      provider: view("unavailable", "claude"),
      layout: "stack",
    });
    expect(
      screen.getByText("Can't reach Claude. Check your connection."),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Retry" })).toBeTruthy();
    expect(screen.getAllByText("No reading yet")).toHaveLength(2);
    expect(screen.getByText("5-hour")).toBeTruthy();
    expect(screen.getByText("7-day")).toBeTruthy();
    // No meter role: there is no value to claim.
    expect(screen.queryAllByRole("meter")).toHaveLength(0);
  });

  it("draws the loading pulse in each slot while checking", () => {
    render(PlanProvider, {
      provider: view("pending", "codex"),
      layout: "inline",
    });
    expect(screen.getAllByText("Checking Codex…")).toHaveLength(2);
    expect(screen.getByText("Checking Codex")).toBeTruthy();
  });

  it("shows one meter per window with the heading as a link", () => {
    render(PlanProvider, {
      provider: view("full", "claude"),
      layout: "beside",
    });
    expect(screen.getAllByRole("meter")).toHaveLength(2);
    expect(screen.getByRole("button", { name: "Claude Max 5x" })).toBeTruthy();
  });
});

describe("OtherProvider", () => {
  it("shows a dollar balance as a figure", () => {
    render(OtherProvider, { provider: view("full", "deepseek") });
    expect(screen.getByText("$18.40")).toBeTruthy();
    expect(screen.getByText("Available")).toBeTruthy();
  });

  it("offers Retry for a signed-out Antigravity and the key for DeepSeek", () => {
    render(OtherProvider, { provider: view("full", "antigravity") });
    // The name is its own span, which a compact list row hides (the heading says it).
    expect(
      screen.getByText(
        (_, node) =>
          node?.tagName === "P" &&
          node.textContent.trim() ===
            "No Antigravity usage to show. Use agy once, and check you're signed in.",
      ),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Retry" })).toBeTruthy();
    cleanup();
    render(OtherProvider, { provider: view("unavailable", "deepseek") });
    expect(screen.getByText("DEEPSEEK_API_KEY")).toBeTruthy();
  });

  it("is honest about a provider with no source", () => {
    render(OtherProvider, { provider: view("full", "grok") });
    expect(screen.getByText("No source Flashboard can read yet.")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });
});
