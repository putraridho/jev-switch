// Chat's head before the first turn: Sessions and the title share one row at compact and
// medium. The welcome block's `.empty` rule once matched the head too, stacking it into a
// column with the Sessions button centred on a row of its own.

import { expect, test } from "@playwright/test";
import { openScreen } from "./_harness/index.ts";

for (const width of [360, 720] as const) {
  test(`Sessions sits beside the title at ${String(width)} px`, async ({
    page,
  }) => {
    await openScreen(page, {
      fixture: "mixed",
      theme: "light",
      width,
      route: { name: "chat" },
    });
    const head = page.locator("header.chat-head");
    const button = head.getByRole("button", { name: "Sessions" });
    const title = head.getByText("New session", { exact: true });
    await expect(title).toBeVisible();
    const b = await button.boundingBox();
    const t = await title.boundingBox();
    if (b === null || t === null) throw new Error("head not laid out");
    expect(b.x + b.width).toBeLessThanOrEqual(t.x);
    expect(Math.abs(b.y + b.height / 2 - (t.y + t.height / 2))).toBeLessThan(4);
  });
}
