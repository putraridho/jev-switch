// Chat: every chat state at the three design widths in both themes has no axe violation of
// any impact, the main states are captured as reviewed baselines, and the keyboard paths the
// QA pass found broken (UI-01, UI-02, UI-06, UI-09, UI-11, UI-12) are walked in a real
// browser. Chat states come from the mock (`&chat=<state>`, src/lib/ipc/chat-fixtures.ts).

import { expect, test, type Locator, type Page } from "@playwright/test";
import { FIXTURE_NOW_MS } from "../../src/lib/ipc/fixtures";
import {
  chatScenarios,
  type ChatScenario,
} from "../../src/lib/ipc/chat-fixtures";
import {
  expectNoAxeViolations,
  themes,
  type ThemeName,
} from "./_harness/index.ts";

const widths = [360, 720, 1024, 1440] as const;

async function openChat(
  page: Page,
  scenario: ChatScenario,
  theme: ThemeName,
  width: number,
  height = 800,
): Promise<void> {
  await page.setViewportSize({ width, height });
  await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
  await page.clock.setFixedTime(FIXTURE_NOW_MS);
  // A fresh document each time: a new chat state needs a new mock client.
  await page.goto("about:blank");
  await page.goto(`/#view=chat&theme=${theme}&fixture=mixed&chat=${scenario}`);
  await page.locator("main").waitFor();
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

/** The reader scrolls the conversation up by `px` with the mouse wheel, as a person does
 *  (a scroll position set by script is layout, which the chat corrects). */
async function readUp(page: Page, log: Locator, px: number): Promise<void> {
  const box = await log.boundingBox();
  if (box === null) throw new Error("the conversation is not shown");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  for (let left = px; left > 0; left -= 2000) {
    await page.mouse.wheel(0, -Math.min(left, 2000));
  }
}

/** The states captured as baselines, with the widths they are captured at. */
const captured: Partial<Record<ChatScenario, readonly number[]>> = {
  empty: [360, 1440],
  conversation: [360, 720, 1024, 1440],
  streaming: [1440],
  longturn: [360],
  agentturn: [360, 1440],
  approval_long: [1024],
  approval_edit: [360],
  attach_errors: [360],
  failed: [1024],
  stopped: [360],
  queued: [1440],
  limit: [1440],
  team: [1440],
};

for (const scenario of chatScenarios) {
  for (const theme of themes) {
    for (const width of widths) {
      test(`axe: chat ${scenario} ${theme} ${String(width)}`, async ({
        page,
      }) => {
        test.setTimeout(90_000);
        await openChat(page, scenario, theme, width);
        // Every chat opens at its latest turn, so the way back down is never offered.
        await expect(
          page.getByRole("button", { name: /^Jump to latest/ }),
        ).toBeHidden();
        await expectNoAxeViolations(page);
        if (theme === "light" && captured[scenario]?.includes(width)) {
          await expect(page).toHaveScreenshot(
            `chat-${scenario}-${String(width)}.png`,
          );
        }
      });
    }
  }
}

test("the dark conversation at compact and wide+ matches its baseline", async ({
  page,
}) => {
  for (const width of [360, 1440]) {
    await openChat(page, "conversation", "dark", width);
    await expect(page).toHaveScreenshot(
      `chat-conversation-${String(width)}-dark.png`,
    );
  }
});

test("the long Antigravity turn stays calm in the dark at compact and wide+", async ({
  page,
}) => {
  for (const width of [360, 1440]) {
    await openChat(page, "agentturn", "dark", width);
    await expect(page).toHaveScreenshot(
      `chat-agentturn-${String(width)}-dark.png`,
    );
  }
});

/** The rail's turn map, once it has measured itself and drawn. */
async function turnMap(page: Page) {
  const map = page.getByRole("slider", { name: /^Turn map/ }).first();
  await expect(map.locator(".mark").first()).toBeAttached();
  return map;
}

test("the turn map: a card on hover, zoom, pan, rotate and reset, then the larger view", async ({
  page,
}) => {
  await openChat(page, "bigturn", "light", 1440);
  const map = await turnMap(page);
  await expect(map).toHaveAccessibleDescription(
    /^This turn: 81 steps in 7 phases, now searching settings in CHANGELOG\.md, 1 failed command\b/,
  );
  await expect(map.locator(".mark")).toHaveCount(32);
  // No stars, spikes or crosses: every mark is a circle, a square or a triangle.
  await expect(map.locator(".mark polygon, .mark line")).toHaveCount(0);
  const failed = map.locator('.mark[data-kind="failed"]');
  const box = await failed.boundingBox();
  if (box === null) throw new Error("no failed mark");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await expect(page.locator(".card")).toContainText("Command failed");
  await expect(page.locator("section").filter({ has: map })).toHaveScreenshot(
    "turnmap-rail-hover-light.png",
  );

  const where = () => failed.getAttribute("transform");
  const before = await where();
  const frame = await map.boundingBox();
  if (frame === null) throw new Error("no map");
  const mid = { x: frame.x + frame.width / 2, y: frame.y + frame.height / 2 };
  await page.mouse.move(mid.x, mid.y);
  await page.mouse.wheel(0, -300);
  await expect.poll(where).not.toBe(before);
  const zoomed = await where();
  await page.mouse.down();
  await page.mouse.move(mid.x + 30, mid.y + 10, { steps: 4 });
  await page.mouse.up();
  await expect.poll(where).not.toBe(zoomed);
  await map.dblclick({ position: { x: 4, y: 4 } });
  await expect.poll(where).toBe(before);
  await map.focus();
  await page.keyboard.press("r");
  await expect.poll(where).not.toBe(before);
  await page.keyboard.press("0");
  await expect.poll(where).toBe(before);
  await page.keyboard.press("+");
  await expect.poll(where).not.toBe(before);
  await page.getByRole("button", { name: "Reset view" }).click();
  await expect.poll(where).toBe(before);

  await page.getByRole("button", { name: "Open turn map, 81 steps" }).click();
  const dialog = page.getByRole("dialog", { name: "This turn" });
  await expect(
    dialog.getByRole("list", { name: "What the marks mean" }),
  ).toBeVisible();
  await expect(dialog.locator(".mark")).toHaveCount(32);
  await expectNoAxeViolations(page);
  await expect(page).toHaveScreenshot("chat-bigturn-expanded-1440.png");
});

test("the turn map walks its marks by keyboard and says each one", async ({
  page,
}) => {
  await openChat(page, "bigturn", "dark", 1440);
  await turnMap(page);
  await page.getByRole("button", { name: "Open turn map, 81 steps" }).click();
  const dialog = page.getByRole("dialog", { name: "This turn" });
  const map = dialog.getByRole("slider", { name: "Turn map" });
  await expect(map.locator(".mark").first()).toBeAttached();
  await map.focus();
  await page.keyboard.press("Home");
  await expect(dialog.locator(".card")).toContainText("Look · 13 steps");
  for (let i = 0; i < 6; i++) await page.keyboard.press("ArrowRight");
  await expect(dialog.locator(".card")).toContainText("Write · 5 steps");
  await expect(map.locator(".phase.on")).toBeVisible();
  await expect(dialog.locator("[aria-live=polite]")).toContainText(
    "Write · 5 steps, steps 33–37 of 81",
  );
  await expect(dialog.locator(".stars")).toHaveScreenshot(
    "turnmap-expanded-focus-dark.png",
  );
  await page.keyboard.press("End");
  await expect(dialog.locator(".card")).toContainText("Running · search");
  await expect(
    dialog
      .getByRole("list", { name: "Steps of this turn" })
      .getByRole("listitem"),
  ).toHaveCount(32);
  await expectNoAxeViolations(page);
});

for (const scenario of ["bigturn", "agentturn"] as const) {
  for (const theme of themes) {
    test(`the turn map of ${scenario} in the ${theme} rail and larger view`, async ({
      page,
    }) => {
      await openChat(page, scenario, theme, 1440);
      const map = await turnMap(page);
      await expect(map).toHaveScreenshot(
        `turnmap-rail-${scenario}-${theme}.png`,
      );
      await map.focus();
      await page.keyboard.press("Enter");
      const dialog = page.getByRole("dialog", { name: "This turn" });
      const big = dialog.getByRole("slider", { name: "Turn map" });
      await expect(big.locator(".mark").first()).toBeAttached();
      await expect(big).toHaveScreenshot(
        `turnmap-expanded-${scenario}-${theme}.png`,
      );
      if (scenario === "bigturn") {
        const write = big.locator('.mark[data-mark="6"]');
        const box = await write.boundingBox();
        if (box === null) throw new Error("no mark");
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
        await expect(dialog.locator(".card")).toContainText("+184");
        await expect(dialog.locator(".stars")).toHaveScreenshot(
          `turnmap-hover-${theme}.png`,
        );
      }
    });
  }
}

test("sessions are reachable below 1280 px: drawer at compact, icon column at wide (UI-02)", async ({
  page,
}) => {
  await openChat(page, "conversation", "light", 360);
  await page
    .getByRole("button", { name: "Sessions" })
    .filter({ visible: true })
    .click();
  const drawer = page.getByRole("dialog", { name: "Sessions" });
  await expect(
    drawer.getByRole("button", { name: "New session" }),
  ).toBeVisible();
  await expect(
    drawer.getByRole("searchbox", { name: "Search sessions" }),
  ).toBeVisible();
  await expectNoAxeViolations(page);
  await page.keyboard.press("Escape");
  await expect(drawer).toBeHidden();

  await openChat(page, "conversation", "light", 1024);
  await page.getByRole("button", { name: "Search sessions" }).click();
  await expect(
    page.getByRole("dialog", { name: "Sessions" }).getByRole("searchbox"),
  ).toBeFocused();
});

test("usage opens as a bottom sheet at compact and an overlay at medium", async ({
  page,
}) => {
  await openChat(page, "conversation", "light", 360);
  await page
    .getByRole("button", { name: /^Usage and this session/ })
    .filter({ visible: true })
    .click();
  await expect(page.getByRole("dialog", { name: "Usage" })).toBeVisible();
  await expectNoAxeViolations(page);
  await page.keyboard.press("Escape");

  await openChat(page, "conversation", "light", 720);
  await page
    .getByRole("button", { name: /^Usage and this session/ })
    .filter({ visible: true })
    .click();
  await expect(
    page.getByRole("dialog", { name: "This session" }),
  ).toBeVisible();
});

test("the composer never overflows and keeps Send in reach at every width (UI-01)", async ({
  page,
}) => {
  await openChat(page, "attach_errors", "light", 320, 480);
  for (let width = 320; width <= 1920; width += 40) {
    await page.setViewportSize({ width, height: 480 });
    const send = page.getByRole("button", { name: /^Send/ });
    const box = await send.boundingBox();
    const form = await page
      .getByRole("form", { name: "Message" })
      .boundingBox();
    expect(box, `Send at ${String(width)}`).not.toBeNull();
    expect(form).not.toBeNull();
    if (box && form) {
      expect(
        box.x + box.width,
        `Send inside at ${String(width)}`,
      ).toBeLessThanOrEqual(form.x + form.width + 1);
    }
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(width);
  }
  // Refused attachments never hold Send.
  await expect(page.getByRole("button", { name: /^Send/ })).toBeEnabled();
});

test("the mode and model sheet opens from the compact composer", async ({
  page,
}) => {
  await openChat(page, "conversation", "light", 360);
  await page.getByRole("button", { name: /Change mode and model/ }).click();
  const sheet = page.getByRole("dialog", { name: "Mode and model" });
  await expect(sheet.getByRole("radio", { name: /Plan/ })).toBeVisible();
  await expect(
    sheet.getByRole("button", { name: "Set up Grok" }),
  ).toBeVisible();
  // Each provider's models are listed under it, and one can be pinned.
  const opus = sheet.getByRole("radio", { name: "Claude · claude-opus-5-5" });
  await opus.check();
  await expect(opus).toBeChecked();
  await expect(
    sheet.getByRole("radio", { name: "Grok · grok-4.7" }),
  ).toBeDisabled();
  await expectNoAxeViolations(page);
});

test("the Model popover pins a specific model from the keyboard", async ({
  page,
}) => {
  await openChat(page, "conversation", "light", 1280);
  await page.getByRole("button", { name: "Model: Auto. Change model" }).click();
  const group = page.getByRole("radiogroup", { name: "Model" });
  await expect(group.getByRole("radio", { name: /^Auto/ })).toBeFocused();
  await expect(
    group.getByRole("radio", { name: "Codex · gpt-6.1-sol" }),
  ).toBeVisible();
  await expectNoAxeViolations(page);
  await expect(page).toHaveScreenshot("chat-model-popover-1280.png");
  // Auto → Claude → its first model, then Enter pins it.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(
    group.getByRole("radio", { name: "Claude · claude-sonnet-5-5" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(group).toBeHidden();
  await expect(
    page.getByRole("button", {
      name: "Model: Claude · claude-sonnet-5-5. Change model",
    }),
  ).toBeFocused();
});

test("the transcript and long code scroll from the keyboard (UI-06)", async ({
  page,
}) => {
  await openChat(page, "rich", "light", 1024, 600);
  const log = page.getByRole("log", { name: "Conversation" });
  await expect(log).toHaveAttribute("tabindex", "0");
  await log.focus();
  await page.keyboard.press("Home");
  await expect.poll(() => log.evaluate((node) => node.scrollTop)).toBe(0);
  await page.keyboard.press("PageDown");
  await expect
    .poll(() => log.evaluate((node) => node.scrollTop))
    .toBeGreaterThan(0);
  await expect(page.locator("pre.md-code")).toHaveAttribute("tabindex", "0");
});

test("an approval starts safe: the heading, or Deny outside the folder (UI-12)", async ({
  page,
}) => {
  await openChat(page, "approval", "light", 1024);
  await expect(
    page.getByRole("heading", { name: /wants to run a command/ }),
  ).toBeFocused();
  await openChat(page, "approval_long", "dark", 360);
  await expect(page.getByRole("button", { name: "Deny" })).toBeFocused();
  await expect(page.getByRole("button", { name: /Always allow/ })).toHaveCount(
    0,
  );
  await expectNoAxeViolations(page);
});

test("Enter queues during a turn and the queue shows it (decision 3)", async ({
  page,
}) => {
  await openChat(page, "streaming", "light", 1440);
  const box = page.getByRole("textbox", { name: "Prompt" });
  await box.fill("Also check the tray window");
  await box.press("Enter");
  await expect(
    page.getByRole("region", { name: "Queued messages" }),
  ).toContainText("Also check the tray window");
  await expect(box).toHaveValue("");
});

test("New session leaves focus in the prompt (UI-11)", async ({ page }) => {
  await openChat(page, "conversation", "light", 1440);
  await page
    .getByRole("complementary", { name: "Sessions" })
    .getByRole("button", { name: "New session" })
    .click();
  await expect(page.getByRole("textbox", { name: "Prompt" })).toBeFocused();
});

test("a saved session's menu floats clear of the list, from ⋯ or a right-click", async ({
  page,
}) => {
  await openChat(page, "manysessions", "dark", 1440);
  const saved = page.getByRole("navigation", { name: "Saved sessions" });
  const row = saved
    .getByText("Strict review of PR 2598", { exact: true })
    .first();
  await row.hover();
  await page
    .getByRole("button", { name: "Actions for Strict review of PR 2598" })
    .click();
  const menu = page.getByRole("menu", {
    name: "Actions for Strict review of PR 2598",
  });
  await expect(menu).toBeVisible();
  await expect(menu).toBeFocused();
  const box = await menu.boundingBox();
  expect(box?.x ?? -1).toBeGreaterThanOrEqual(0);
  await expectNoAxeViolations(page);
  await expect(page).toHaveScreenshot("chat-session-menu-1440-dark.png");
  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
  await row.click({ button: "right", position: { x: 20, y: 8 } });
  await expect(menu).toBeVisible();
  const rowBox = await row.boundingBox();
  const atPointer = await menu.boundingBox();
  expect(Math.round(atPointer?.x ?? 0)).toBe(Math.round((rowBox?.x ?? 0) + 20));
});

test("switching to a long session draws its latest turns; scrolling up brings the earlier ones", async ({
  page,
}) => {
  await openChat(page, "longsessions", "dark", 1440);
  const log = page.getByRole("log", { name: "Conversation" });
  const turns = log.locator("article.msg");
  await expect(turns).toHaveCount(30);
  await page
    .getByRole("navigation", { name: "Saved sessions" })
    .getByRole("button", { name: /^Usage ledger rewrite/ })
    .click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Usage ledger rewrite" }),
  ).toBeVisible();
  await expect(turns).toHaveCount(30);
  await expect(turns.last()).toContainText("Usage ledger rewrite: step 150");
  // Back up to the top: the next step of earlier turns is drawn above, and the turn that
  // was first stays where the reader is.
  const top = await log.evaluate((el) => el.scrollTop);
  await readUp(page, log, top);
  await expect(turns).toHaveCount(70);
  // The turn that was first is now after the 40 drawn above it, still in view.
  await expect(turns.nth(40)).toBeInViewport();
});

test("a switch lands at the latest turn even when the reader was mid-way up; the jump button brings it back", async ({
  page,
}) => {
  await openChat(page, "longsessions", "dark", 1440);
  const log = page.getByRole("log", { name: "Conversation" });
  const gap = (): Promise<number> =>
    log.evaluate((el) =>
      Math.round(el.scrollHeight - el.scrollTop - el.clientHeight),
    );
  const jump = page.getByRole("button", { name: /^Jump to latest/ });
  await expect.poll(gap).toBeLessThanOrEqual(1);
  await expect(jump).toBeHidden();

  // Reading mid-way up the conversation: the button offers the way back down.
  await readUp(page, log, 4000);
  await expect(jump).toBeVisible();
  await expectNoAxeViolations(page);

  // Another session opens at its latest turn, not where the last one was left.
  await page
    .getByRole("navigation", { name: "Saved sessions" })
    .getByRole("button", { name: /^Usage ledger rewrite/ })
    .click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Usage ledger rewrite" }),
  ).toBeVisible();
  await expect.poll(gap).toBeLessThanOrEqual(1);
  await expect(jump).toBeHidden();

  await readUp(page, log, 20_000);
  await jump.click();
  await expect.poll(gap).toBeLessThanOrEqual(1);
  await expect(jump).toBeHidden();
});

test("a reader at the bottom stays there while a turn streams and when it ends", async ({
  page,
}) => {
  await openChat(page, "longsessions", "light", 1440);
  const log = page.getByRole("log", { name: "Conversation" });
  const gap = (): Promise<number> =>
    log.evaluate((el) =>
      Math.round(el.scrollHeight - el.scrollTop - el.clientHeight),
    );
  const jump = page.getByRole("button", { name: /^Jump to latest/ });
  await expect.poll(gap).toBeLessThanOrEqual(1);
  await page.getByRole("textbox", { name: "Prompt" }).fill("Do the next step");
  await page.keyboard.press("Enter");
  await expect(log.locator(".streaming")).toBeVisible();
  // Layout moving the scroll position mid-turn (a block shrinking, the engine clamping it)
  // is not the reader scrolling up: the chat goes back to the latest.
  await log.evaluate((el) => {
    el.scrollTop -= 300;
  });
  await expect.poll(gap).toBeLessThanOrEqual(1);
  await expect(jump).toBeHidden();
  // The turn ends (the reply replaces what streamed, its thoughts fold under it).
  await expect(log.locator(".streaming")).toHaveCount(0);
  await expect(turns(log).last()).toContainText("Streamed reply: step 1");
  await expect.poll(gap).toBeLessThanOrEqual(1);
  await expect(jump).toBeHidden();
});

function turns(log: Locator): Locator {
  return log.locator("article.msg");
}
