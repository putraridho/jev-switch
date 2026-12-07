// `use:cssVars={{ "--rail-w": "320px" }}`: sets custom properties on an element through
// the CSSOM (`style.setProperty`), which the CSP allows where a style attribute or the
// `style:` directive is not (DESIGN 8.8). An `undefined` value removes the property, so
// the stylesheet's default applies.

export type CssVars = Record<string, string | undefined>;

function apply(node: HTMLElement, next: CssVars, previous: CssVars): void {
  for (const name of Object.keys(previous)) {
    if (!(name in next)) node.style.removeProperty(name);
  }
  for (const name of Object.keys(next)) {
    const value = next[name];
    if (value === undefined) node.style.removeProperty(name);
    else node.style.setProperty(name, value);
  }
}

export function cssVars(
  node: HTMLElement,
  vars: CssVars,
): { update: (next: CssVars) => void; destroy: () => void } {
  let current = vars;
  apply(node, current, {});
  return {
    update(next) {
      apply(node, next, current);
      current = next;
    },
    destroy() {
      apply(node, {}, current);
    },
  };
}
