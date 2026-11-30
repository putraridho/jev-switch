// Guards for the design foundation: rules a reviewer would otherwise have to remember.
//
// 1. Faint is for waffle cells, hairlines and control borders, never for reading text
//    (UI-05: it is 3.5:1). Text that steps back uses --color-muted (4.5:1 or better).
// 2. Layout breakpoints come from breakpoints.ts as custom media (`@media (--compact)`).
//    A raw width or height query is allowed only in the files listed below, each a TODO
//    for the agent that redesigns that screen.

import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";
import { resolveCustomMedia } from "./custom-media";
import { widthClassOf } from "./breakpoints";

const root = join(process.cwd(), "src");

function files(dir: string): string[] {
  const found: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) found.push(...files(path));
    else if (/\.(svelte|css)$/.test(entry.name)) found.push(path);
  }
  return found;
}

const sources = files(root).map((path) => ({
  path: relative(process.cwd(), path),
  text: readFileSync(path, "utf8"),
}));

/** TODO(screen redesign): these screens still use their own breakpoints. */
const RAW_MEDIA_ALLOWED: readonly string[] = [
  "src/lib/components/chat/ChatTurn.svelte",
  "src/screens/Chat.svelte",
  "src/screens/Overview.svelte",
  "src/screens/ProviderDetail.svelte",
];

describe("design rules", () => {
  it("never sets reading text in the faint grey", () => {
    const offenders = sources
      .filter((file) =>
        /(^|[\s;{])color:\s*var\(--color-faint\)/m.test(file.text),
      )
      .map((file) => file.path);
    expect(offenders).toEqual([]);
  });

  it("writes layout breakpoints as custom media", () => {
    const offenders = sources
      .filter((file) => !RAW_MEDIA_ALLOWED.includes(file.path))
      .filter((file) =>
        /@media[^{]*\((min-|max-)?(width|height)\b/.test(file.text),
      )
      .map((file) => file.path);
    expect(offenders).toEqual([]);
  });

  it("resolves every custom media name and rejects a typo", () => {
    expect(resolveCustomMedia("(--compact)")).toBe("(width < 32.5rem)");
    expect(resolveCustomMedia("(--wide-up) and (--short)")).toBe(
      "(width >= 56.25rem) and (height <= 35rem)",
    );
    expect(() => resolveCustomMedia("(--compactt)")).toThrow(/Unknown/);
  });

  it("puts each width in its class at the edges", () => {
    expect(
      [319, 519, 520, 899, 900, 1279, 1280, 1920].map((px) => widthClassOf(px)),
    ).toEqual([
      "compact",
      "compact",
      "medium",
      "medium",
      "wide",
      "wide",
      "wideplus",
      "wideplus",
    ]);
    expect(widthClassOf(1024, 32)).toBe("compact");
  });
});
