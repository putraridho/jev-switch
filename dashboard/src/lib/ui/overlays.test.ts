import { cleanup, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { createRawSnippet } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { closeTopmost } from "../escape";
import BottomSheet from "./BottomSheet.svelte";
import Dialog from "./Dialog.svelte";
import Drawer from "./Drawer.svelte";
import { animationMs, parseDuration, waitForExit } from "./motion";
import ToastHost from "./ToastHost.svelte";
import { toasts } from "./toasts.svelte";

afterEach(() => {
  cleanup();
  toasts.clear();
  document.body.replaceChildren();
});

const body = createRawSnippet(() => ({
  render: () => `<div><button data-autofocus>Inside</button></div>`,
}));

function opener(): HTMLButtonElement {
  const button = document.createElement("button");
  button.textContent = "Opener";
  document.body.append(button);
  button.focus();
  return button;
}

/** Opens a surface; the result closes it again by setting `open` to false. */
type Mount = (onclose: () => void, open?: boolean) => () => Promise<void>;

const surfaces: readonly { name: string; mount: Mount }[] = [
  {
    name: "Dialog",
    mount: (onclose, open = true) => {
      const view = render(Dialog, {
        open,
        title: "Remove server?",
        onclose,
        children: body,
      });
      return () => view.rerender({ open: false });
    },
  },
  {
    name: "BottomSheet",
    mount: (onclose, open = true) => {
      const view = render(BottomSheet, {
        open,
        label: "Remove server?",
        onclose,
        children: body,
      });
      return () => view.rerender({ open: false });
    },
  },
  {
    name: "Drawer",
    mount: (onclose, open = true) => {
      const view = render(Drawer, {
        open,
        label: "Remove server?",
        onclose,
        children: body,
      });
      return () => view.rerender({ open: false });
    },
  },
];

for (const surface of surfaces) {
  const open = surface.mount;
  describe(surface.name, () => {
    it("is a dialog named by its title, with focus inside", () => {
      opener();
      open(() => undefined);
      expect(
        screen.getByRole("dialog", { name: "Remove server?" }),
      ).toBeTruthy();
      expect(document.activeElement?.textContent).toBe("Inside");
    });

    it("closes on Esc and on the scrim, through onclose", async () => {
      const onclose = vi.fn<() => void>();
      open(onclose);
      expect(closeTopmost()).toBe(true);
      const scrim = document.querySelector(".scrim");
      if (scrim instanceof HTMLElement) await userEvent.click(scrim);
      expect(onclose).toHaveBeenCalledTimes(2);
    });

    it("leaves when open turns false and gives focus back", async () => {
      const button = opener();
      const close = open(() => undefined);
      expect(document.activeElement).not.toBe(button);
      await close();
      await vi.waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
      });
      expect(document.activeElement).toBe(button);
      expect(closeTopmost()).toBe(false);
    });

    it("renders nothing while closed", () => {
      open(() => undefined, false);
      expect(screen.queryByRole("dialog")).toBeNull();
    });
  });
}

describe("Dialog actions", () => {
  it("draws its actions under the body", () => {
    render(Dialog, {
      title: "Turn it on?",
      role: "alertdialog",
      onclose: () => undefined,
      actions: createRawSnippet(() => ({
        render: () =>
          `<div><button>Cancel</button><button>Turn on</button></div>`,
      })),
    });
    expect(
      screen.getByRole("alertdialog", { name: "Turn it on?" }),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Turn on" })).toBeTruthy();
  });
});

describe("ToastHost", () => {
  it("shows a toast, runs its action and speaks errors assertively", async () => {
    const retry = vi.fn<() => void>();
    render(ToastHost);
    toasts.show({
      tone: "error",
      message: "Refresh failed.",
      action: { label: "Retry", run: retry },
    });
    const region = await screen.findByRole("region", { name: "Notifications" });
    expect(region.textContent).toContain("Refresh failed.");
    await vi.waitFor(() => {
      expect(screen.getByRole("alert").textContent).toBe("Refresh failed.");
    });
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(retry).toHaveBeenCalledOnce();
    expect(toasts.items).toHaveLength(0);
  });

  it("times info out, pausing while hovered, and closes on ✕", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    render(ToastHost);
    toasts.show({ message: "Saved", tone: "success", durationMs: 1000 });
    const toast = await screen.findByRole("group", { name: "Saved" });
    toast.dispatchEvent(new PointerEvent("pointerenter"));
    await vi.advanceTimersByTimeAsync(2000);
    expect(toasts.items).toHaveLength(1);
    toast.dispatchEvent(new PointerEvent("pointerleave"));
    await vi.advanceTimersByTimeAsync(1100);
    expect(toasts.items).toHaveLength(0);
    toasts.show({ message: "Copied" });
    await vi.advanceTimersByTimeAsync(10);
    (await screen.findByRole("button", { name: "Close" })).click();
    expect(toasts.items).toHaveLength(0);
    vi.useRealTimers();
  });
});

describe("motion", () => {
  it("reads CSS times", () => {
    expect(parseDuration("325ms")).toBe(325);
    expect(parseDuration("0.2s")).toBe(200);
    expect(parseDuration("")).toBe(0);
  });

  it("finishes at once when nothing animates", async () => {
    const node = document.createElement("div");
    expect(animationMs(node)).toBe(0);
    await expect(waitForExit(node)).resolves.toBeUndefined();
    await expect(waitForExit(null)).resolves.toBeUndefined();
  });
});
