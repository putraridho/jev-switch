// The header's Usage · Chat · Settings: after every switch the sliding pill sits over the
// view marked current, at every header layout. It once stayed on the view just left, so the
// current view's words (paper on paper) vanished and the pill lit the wrong tab.

import { expect, test, type Page } from "@playwright/test";
import { openScreen } from "./_harness/index.ts";

const WIDTHS = [360, 720, 1200] as const;
const ORDER = ["Settings", "Chat", "Usage", "Chat", "Settings", "Usage"];

async function pillOverCurrent(page: Page): Promise<void> {
  await expect
    .poll(() =>
      page.evaluate(() => {
        const nav = document.querySelector(
          'header nav[aria-label="Flashboard"]',
        );
        const thumb = nav?.querySelector(".thumb");
        const current = nav?.querySelector('[aria-current="page"]');
        if (
          !(thumb instanceof HTMLElement) ||
          !(current instanceof HTMLElement)
        )
          return "missing";
        const a = thumb.getBoundingClientRect();
        const b = current.getBoundingClientRect();
        const off = Math.max(
          Math.abs(a.left - b.left),
          Math.abs(a.width - b.width),
        );
        return off < 1 ? "over" : `off by ${String(off)}px`;
      }),
    )
    .toBe("over");
}

for (const width of WIDTHS) {
  test(`the pill follows the current view at ${String(width)} px`, async ({
    page,
  }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await openScreen(page, {
      fixture: "mixed",
      theme: "light",
      width,
      route: { name: "overview" },
    });
    const nav = page.getByRole("navigation", { name: "Flashboard" });
    await expect(nav.getByRole("button")).toHaveText([
      "Usage",
      "Chat",
      "Settings",
    ]);
    await pillOverCurrent(page);
    for (const name of ORDER) {
      await nav.getByRole("button", { name, exact: true }).click();
      await expect(
        nav.getByRole("button", { name, exact: true }),
      ).toHaveAttribute("aria-current", "page");
      await expect(nav.getByRole("button")).toHaveText([
        "Usage",
        "Chat",
        "Settings",
      ]);
      await pillOverCurrent(page);
    }
  });
}
