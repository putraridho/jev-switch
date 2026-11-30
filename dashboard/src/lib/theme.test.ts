import { describe, expect, it } from "vitest";
import { createThemeSync, resolveTheme, themeFromHash } from "./theme";

describe("theme", () => {
  it("reads an override from either fragment spelling", () => {
    expect(themeFromHash("#view=chat&theme=dark")).toBe("dark");
    expect(themeFromHash("#/settings?theme=light")).toBe("light");
    expect(themeFromHash("#theme=sepia")).toBeNull();
  });

  it("resolves the stored setting unless overridden", () => {
    expect(resolveTheme("system", null)).toBeNull();
    expect(resolveTheme("dark", null)).toBe("dark");
    expect(resolveTheme("light", "dark")).toBe("dark");
  });

  it("applies the stored theme once settings load", () => {
    const root = document.createElement("html");
    const sync = createThemeSync(null, root);
    sync("dark", false);
    expect(root.dataset["theme"]).toBeUndefined();
    sync("dark", true);
    expect(root.dataset["theme"]).toBe("dark");
    sync("light", true);
    expect(root.dataset["theme"]).toBe("light");
    sync("system", true);
    expect(root.dataset["theme"]).toBeUndefined();
  });

  it("keeps the URL override until the user picks a theme", () => {
    const root = document.createElement("html");
    const sync = createThemeSync("dark", root);
    expect(root.dataset["theme"]).toBe("dark");
    sync("system", true);
    expect(root.dataset["theme"]).toBe("dark");
    sync("light", true);
    expect(root.dataset["theme"]).toBe("light");
  });
});
