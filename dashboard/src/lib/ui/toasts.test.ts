import { afterEach, describe, expect, it } from "vitest";
import { MAX_TOASTS, TOAST_MS, toasts } from "./toasts.svelte";

afterEach(() => {
  toasts.clear();
});

describe("toasts", () => {
  it("keeps the newest three, oldest first", () => {
    for (const n of [1, 2, 3, 4]) toasts.show({ message: `t${String(n)}` });
    expect(toasts.items.map((toast) => toast.message)).toEqual([
      "t2",
      "t3",
      "t4",
    ]);
    expect(toasts.items).toHaveLength(MAX_TOASTS);
  });

  it("times info out and keeps errors until closed", () => {
    toasts.show({ message: "Saved", tone: "success" });
    toasts.show({ message: "Refresh failed", tone: "error" });
    expect(toasts.items.map((toast) => toast.durationMs)).toEqual([
      TOAST_MS,
      null,
    ]);
  });

  it("dismisses by id", () => {
    const id = toasts.show({ message: "Saved" });
    toasts.show({ message: "Other" });
    toasts.dismiss(id);
    toasts.dismiss(999);
    expect(toasts.items.map((toast) => toast.message)).toEqual(["Other"]);
  });
});
