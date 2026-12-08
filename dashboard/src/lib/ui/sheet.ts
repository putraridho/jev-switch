// Per-element layout values without a style attribute. The CSP forbids inline style
// attributes (and security.spec.ts checks the document has none), so a value only script
// knows, such as where a sliding thumb sits, goes into a rule of one constructed style
// sheet the document adopts, keyed by a data attribute. Outside a browser that supports
// constructed sheets, nothing is written and the caller's fallback styles stay.

let shared: CSSStyleSheet | null = null;
let next = 0;

function sheet(): CSSStyleSheet | null {
  if (shared !== null) return shared;
  if (
    typeof document === "undefined" ||
    typeof CSSStyleSheet === "undefined" ||
    !("adoptedStyleSheets" in document)
  )
    return null;
  try {
    shared = new CSSStyleSheet();
  } catch {
    return null;
  }
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, shared];
  return shared;
}

/** A rule of its own for `node`: `set` writes properties, `drop` removes the rule. */
export type OwnRule = {
  set: (props: Readonly<Record<string, string>>) => void;
  drop: () => void;
};

/** Gives `node` a rule of its own (via a `data-rule` attribute), or null when constructed
 * style sheets aren't there (jsdom). */
export function ownRule(node: Element): OwnRule | null {
  const target = sheet();
  if (target === null) return null;
  const id = `r${String(next++)}`;
  node.setAttribute("data-rule", id);
  target.insertRule(`[data-rule="${id}"] {}`, target.cssRules.length);
  const rule = (): CSSStyleRule | null => {
    for (const r of target.cssRules)
      if (r instanceof CSSStyleRule && r.selectorText === `[data-rule="${id}"]`)
        return r;
    return null;
  };
  return {
    set: (props) => {
      const r = rule();
      if (r === null) return;
      for (const name of Object.keys(props))
        r.style.setProperty(name, props[name] ?? "");
    },
    drop: () => {
      const r = rule();
      if (r === null) return;
      const i = [...target.cssRules].indexOf(r);
      if (i >= 0) target.deleteRule(i);
    },
  };
}
