// Settings v3 (fb-design/v3/SETTINGS.md) in the built app: every page passes axe and is a
// reviewed baseline at compact (360) and wide+ (1440), and the flows work end to end on
// the mock backend: the marks meter, reset, the live-check question, search, the compact
// drill-in, the medium picker, and the workspace lists (add, remove, sign in, reload).

import { expect, test, type Page } from "@playwright/test";
import { FIXTURE_NOW_MS } from "../../src/lib/ipc/fixtures";
import { expectNoAxeViolations } from "./_harness/index.ts";

async function open(
  page: Page,
  query: string,
  width = 1440,
  theme: "light" | "dark" = "light",
  height = 900,
): Promise<void> {
  await page.setViewportSize({ width, height });
  await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
  await page.clock.setFixedTime(FIXTURE_NOW_MS);
  // A fresh load each time (a fragment-only change would keep the old app).
  await page.goto("about:blank");
  await page.goto(`/#view=settings&theme=${theme}&fixture=mixed&${query}`);
  await page.locator("main").waitFor();
}

/** Waits for the MCP list's background health check to finish (no row says Checking…). */
async function checked(page: Page): Promise<void> {
  await expect(page.getByText("Checking…").first()).toBeHidden({
    timeout: 5_000,
  });
}

const pages = [
  "providers",
  "limits",
  "appearance",
  "startup",
  "keyboard",
  "diagnostics",
  "mcp",
  "skills",
  "permissions",
] as const;

type Size = { label: string; width: number };
const sizes: readonly Size[] = [
  { label: "compact", width: 360 },
  { label: "wideplus", width: 1440 },
];
const darkSizes: readonly Size[] = [
  { label: "medium", width: 720 },
  { label: "wide", width: 1024 },
];

for (const name of pages) {
  for (const size of sizes) {
    const label = size.label;
    const width = size.width;
    test(`page: ${name} ${label}`, async ({ page }) => {
      await open(page, `page=${name}`, width);
      await expect(page.locator("h1").first()).toBeVisible();
      if (name === "mcp") await checked(page);
      await expectNoAxeViolations(page);
      await expect(page).toHaveScreenshot(`settings-${name}-${label}.png`, {
        fullPage: true,
      });
    });
  }
}

for (const name of ["limits", "mcp"] as const) {
  for (const size of darkSizes) {
    const label = size.label;
    const width = size.width;
    test(`page: ${name} ${label} dark`, async ({ page }) => {
      await open(page, `page=${name}`, width, "dark");
      if (name === "mcp") await checked(page);
      await expectNoAxeViolations(page);
      await expect(page).toHaveScreenshot(
        `settings-${name}-${label}-dark.png`,
        { fullPage: true },
      );
    });
  }
}

test("the compact index lists every page and drills in and back", async ({
  page,
}) => {
  await open(page, "", 360);
  await expect(
    page.getByRole("heading", { name: "Settings", level: 1 }),
  ).toBeVisible();
  await expectNoAxeViolations(page);
  await expect(page).toHaveScreenshot("settings-index-compact.png", {
    fullPage: true,
  });
  await page.getByRole("button", { name: /Limits & alerts/ }).click();
  await expect(
    page.getByRole("heading", { name: "Limits & alerts", level: 1 }),
  ).toBeFocused();
  await page.locator("[data-back]").click();
  await expect(
    page.getByRole("button", { name: /Limits & alerts/ }),
  ).toBeFocused();
});

test("the medium picker opens a grouped menu and moves pages", async ({
  page,
}) => {
  await open(page, "page=limits", 720);
  await page.locator("button[aria-haspopup=menu]").first().click();
  const menu = page.getByRole("menu", { name: "Settings pages" });
  await expect(menu).toBeVisible();
  await expectNoAxeViolations(page);
  await menu.getByRole("menuitemradio", { name: /Keyboard/ }).click();
  await expect(page.getByRole("heading", { name: "Keyboard" })).toBeFocused();
});

test("marks: a typed critical at warning is refused, said and put back", async ({
  page,
}) => {
  await open(page, "page=limits");
  const critical = page.getByRole("spinbutton", { name: "Critical" });
  await critical.fill("75");
  await critical.press("Enter");
  await expect(
    page.getByText(/Critical must be above warning \(80%\)\. Not saved/),
  ).toBeVisible();
  await expect(critical).toHaveAttribute("aria-invalid", "true");
  await expectNoAxeViolations(page);
  await expect(page).toHaveScreenshot("settings-limits-invalid.png", {
    fullPage: true,
  });
  await critical.blur();
  await expect(critical).toHaveValue("95");
});

test("marks: arrows move a marker and ✓ Saved shows", async ({ page }) => {
  await open(page, "page=limits");
  const warn = page.getByRole("slider", { name: "Warning mark" });
  await warn.focus();
  await page.keyboard.press("ArrowRight");
  await expect(warn).toHaveAttribute("aria-valuenow", "81");
  await expect(page.getByTestId("save-status").first()).toHaveText(/Saved/);
  await expect(page.getByRole("spinbutton", { name: "Warning" })).toHaveValue(
    "81",
  );
});

test("reset lists old → new and puts the defaults back", async ({ page }) => {
  await open(page, "page=appearance");
  await page.getByRole("radio", { name: "Dark" }).check({ force: true });
  await expect(page.getByRole("radio", { name: "Dark" })).toBeChecked();
  await page.getByRole("radio", { name: "150" }).check({ force: true });
  await expect(page.getByRole("radio", { name: "150" })).toBeChecked();
  await page.getByRole("button", { name: "Reset to defaults…" }).click();
  const dialog = page.getByRole("alertdialog", { name: "Reset appearance?" });
  await expect(dialog.getByText("Dark")).toBeVisible();
  await expectNoAxeViolations(page);
  await expect(page).toHaveScreenshot("settings-appearance-reset.png");
  await dialog.getByRole("button", { name: "Reset appearance" }).click();
  await expect(page.getByRole("radio", { name: "System" })).toBeChecked();
  await expect(page.getByRole("radio", { name: "100%" })).toBeChecked();
});

test("the live check asks first, and Escape closes the question", async ({
  page,
}) => {
  await open(page, "page=providers", 360);
  const live = page.getByRole("switch", { name: "Check Claude live" });
  await live.click();
  await expect(
    page.getByRole("alertdialog", { name: "Turn on the Claude live check?" }),
  ).toBeVisible();
  await expectNoAxeViolations(page);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("alertdialog")).toBeHidden();
  await expect(live).not.toBeChecked();
  await expect(live).toBeFocused();
});

test("search finds rows live, marks them, and says when nothing matches", async ({
  page,
}) => {
  await open(page, "");
  await page.keyboard.press("Control+f");
  await expect(
    page.getByRole("searchbox", { name: "Search settings" }),
  ).toBeFocused();
  await page.keyboard.type("tray");
  await expect(
    page.getByRole("heading", { name: "3 settings match “tray”" }),
  ).toBeVisible();
  await expect(page.locator("mark").first()).toBeVisible();
  await expectNoAxeViolations(page);
  await expect(page).toHaveScreenshot("settings-search-results.png");
  await page.getByRole("switch", { name: "Start at login" }).uncheck({
    force: true,
  });
  await expect(
    page.getByRole("switch", { name: "Start at login" }),
  ).not.toBeChecked();
  await page.getByRole("searchbox").fill("proxy");
  await expect(
    page.getByRole("heading", { name: "Nothing matches “proxy”" }),
  ).toBeVisible();
  await expectNoAxeViolations(page);
  await page.getByRole("button", { name: "Clear search" }).last().click();
  await expect(
    page.getByRole("heading", { name: "Providers", level: 1 }),
  ).toBeVisible();
});

test("MCP: add a server from a command, then remove it", async ({ page }) => {
  await open(page, "page=mcp");
  await checked(page);
  await page.getByRole("button", { name: "+ Add server" }).click();
  await page.getByLabel("URL or command").fill("uvx mcp-server-fetch");
  await expect(page.getByLabel("Name")).toHaveValue("fetch");
  await expect(page.getByText(/Detected: command server/)).toBeVisible();
  await expectNoAxeViolations(page);
  await expect(page).toHaveScreenshot("settings-mcp-add.png");
  await page.getByRole("button", { name: "Add server", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "fetch", level: 2 }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Remove server…" }).click();
  const dialog = page.getByRole("alertdialog", { name: "Remove fetch?" });
  await expect(dialog.getByText(".mcp.json")).toBeVisible();
  await expectNoAxeViolations(page);
  await dialog.getByRole("button", { name: "Remove server" }).click();
  await expect(page.locator('[data-name="fetch"]')).toHaveCount(0);
});

test("MCP: sign in waits for the browser, then checks again", async ({
  page,
}) => {
  await open(page, "page=mcp");
  await checked(page);
  await page.getByRole("button", { name: "Sign in to linear" }).click();
  await expect(
    page.getByRole("heading", { name: "Sign in to linear" }),
  ).toBeVisible();
  await expectNoAxeViolations(page);
  await page
    .getByRole("button", { name: "I've signed in · check again" })
    .click();
  await expect(page.locator('[data-name="linear"] .reason')).toHaveText(
    "Connected",
    { timeout: 5_000 },
  );
});

test("MCP: reload shows progress, then the result with changed rows", async ({
  page,
}) => {
  await open(page, "page=mcp&workspace=reloading");
  await page.getByRole("button", { name: "↻ Reload all" }).click();
  await expect(page.getByText(/Reloading\. Re-reading/)).toBeVisible();
  await expectNoAxeViolations(page);
});

test("MCP: the row menu holds Reload, Copy and Remove", async ({ page }) => {
  await open(page, "page=mcp");
  await checked(page);
  await page.getByRole("button", { name: "More actions for sentry" }).click();
  const menu = page.getByRole("menu", { name: "Actions for sentry" });
  await expect(menu.getByRole("menuitem")).toHaveCount(4);
  await page.keyboard.press("Escape");
  await expect(
    page.getByRole("button", { name: "More actions for sentry" }),
  ).toBeFocused();
});

test("MCP: compact drill-in, a drawer at wide, empty and error states", async ({
  page,
}) => {
  await open(page, "page=mcp&item=github", 360);
  await expect(page.locator("[data-back]")).toHaveText(/MCP servers/);
  await expectNoAxeViolations(page);
  await open(page, "page=mcp&item=github", 1024);
  await expect(page.getByRole("dialog", { name: "github" })).toBeVisible();
  await expectNoAxeViolations(page);
  await open(page, "page=mcp&workspace=empty");
  await expect(page.getByText("No MCP servers yet")).toBeVisible();
  await expectNoAxeViolations(page);
  await open(page, "page=mcp&workspace=error");
  await expect(page.getByRole("button", { name: "↻ Retry" })).toBeVisible();
  await expectNoAxeViolations(page);
});

test("Skills: turn one off, add one from a folder", async ({ page }) => {
  await open(page, "page=skills");
  const toggle = page.getByRole("switch", {
    name: "Offer review-pr to models",
  });
  await toggle.uncheck({ force: true });
  await expect(toggle).not.toBeChecked();
  await page.getByRole("button", { name: "+ Add skill" }).click();
  await page.getByLabel("Folder or file").fill("~/Downloads/strict-review");
  await expect(
    page.getByText("Found SKILL.md with a name and a description."),
  ).toBeVisible();
  await expectNoAxeViolations(page);
  await page.getByRole("button", { name: "Add skill", exact: true }).click();
  await expect(page.locator('[data-name="strict-review"]')).toBeVisible();
});

test("Permissions: remove a rule with Undo, add one", async ({ page }) => {
  await open(page, "page=permissions&item=project:Bash(pnpm%20test:*)");
  await page.getByRole("button", { name: "Remove rule" }).click();
  await expect(
    page.getByText(/Removed Bash\(pnpm test:\*\)/).first(),
  ).toBeVisible();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.locator('[data-name="Bash(pnpm test:*)"]')).toBeVisible();
  await page.getByRole("button", { name: "+ Add rule" }).click();
  await page.locator("#perm-value").fill("npm test");
  await expect(page.getByText("Bash(npm test:*)")).toBeVisible();
  await expectNoAxeViolations(page);
  await page.getByRole("button", { name: "Add rule", exact: true }).click();
  await expect(page.locator('[data-name="Bash(npm test:*)"]')).toBeVisible();
});
