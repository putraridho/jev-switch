// A PostCSS plugin that resolves the custom media queries of `breakpoints.ts` (`@media
// (--compact)`, `@media (--wide-up) and (--short)`, …) into real queries. Browsers do not
// support `@custom-media` yet, so this runs at build time in Vite (both configs). It has no
// dependency of its own: the plugin is a plain object PostCSS calls.
//
// An unknown name is an error, so a typo fails the build instead of silently never matching.

import { CUSTOM_MEDIA } from "./breakpoints.ts";

const NAME = /\(--([a-z-]+)\)/g;

const table: Readonly<Record<string, string>> = CUSTOM_MEDIA;

/** Replaces every `(--name)` in a media query's params; throws on an unknown name. */
export function resolveCustomMedia(params: string): string {
  return params.replace(NAME, (_whole, name: string) => {
    const query = table[name];
    if (query === undefined) {
      throw new Error(
        `Unknown custom media (--${name}); see src/lib/design/breakpoints.ts`,
      );
    }
    return query;
  });
}

/** The PostCSS plugin: `css: { postcss: { plugins: [customMedia()] } }`. */
export function customMedia(): {
  postcssPlugin: string;
  AtRule: { media: (rule: { params: string }) => void };
} {
  return {
    postcssPlugin: "flashboard-custom-media",
    AtRule: {
      media(rule) {
        if (rule.params.includes("(--"))
          rule.params = resolveCustomMedia(rule.params);
      },
    },
  };
}
