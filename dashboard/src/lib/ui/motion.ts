// Motion primitives (motion-spec-wideplus.png). What arrives moves on a damped spring and
// carries a little past the mark; what leaves is quick and plain (100 ms, ease-in).
//
// The motion itself is CSS: the keyframes live in `src/lib/design/motion.css` and every
// duration and curve is a token (`--duration-spring-firm`, `--ease-spring-heavy`,
// `--duration-exit`, `--ease-in`, …). The reduced-motion block of tokens.css sets every
// duration to 0, so every surface then appears and leaves in place. The lint layer bans
// Svelte transitions and inline styles (CSP), which is why nothing here animates from JS.
//
// What script needs is presence: a surface that is closing must stay in the DOM until
// its exit animation ends. `waitForExit` resolves when it has.
//
// Resizing across a breakpoint never animates: class changes are immediate.

/** A CSS time (`325ms`, `0.2s`) in milliseconds; 0 when unreadable. */
export function parseDuration(value: string): number {
  const text = value.trim();
  const n = Number.parseFloat(text);
  if (!Number.isFinite(n)) return 0;
  return text.endsWith("ms") ? n : text.endsWith("s") ? n * 1000 : n;
}

/** The longest running animation of `node` (duration + delay), in milliseconds. */
export function animationMs(node: Element): number {
  if (typeof getComputedStyle !== "function") return 0;
  const style = getComputedStyle(node);
  const names = style.animationName.split(",").map((name) => name.trim());
  if (names.every((name) => name === "" || name === "none")) return 0;
  const durations = style.animationDuration.split(",").map(parseDuration);
  const delays = style.animationDelay.split(",").map(parseDuration);
  let longest = 0;
  durations.forEach((duration, i) => {
    longest = Math.max(longest, duration + (delays[i] ?? 0));
  });
  return longest;
}

/**
 * Resolves once `node`'s exit animation has finished: on `animationend`, or after its
 * computed duration (plus a frame) if that event never comes. At once when nothing runs
 * (reduced motion, or an engine without CSS animation such as jsdom).
 */
export function waitForExit(node: Element | null): Promise<void> {
  if (node === null) return Promise.resolve();
  const ms = animationMs(node);
  if (ms <= 0) return Promise.resolve();
  return new Promise((resolve) => {
    const done = (): void => {
      clearTimeout(timer);
      node.removeEventListener("animationend", done);
      resolve();
    };
    const timer = setTimeout(done, ms + 32);
    node.addEventListener("animationend", done);
  });
}

/** A token's value as the document resolves it ("" outside a browser). */
export function token(name: string): string {
  if (typeof document === "undefined" || typeof getComputedStyle !== "function")
    return "";
  return getComputedStyle(document.documentElement)
    .getPropertyValue(name)
    .trim();
}

/** A token's duration in milliseconds, read from the document (0 outside a browser). */
export function tokenMs(name: string): number {
  return parseDuration(token(name));
}

/**
 * An action that settles `node` when `key` changes: the new content is already drawn (in
 * the same frame as the change, so nothing waits on it), then it rises 4 px from 70 %
 * opacity over --duration-base. A second change restarts it. Nothing runs on the first
 * value, under reduced motion (the token is 0) or without the Web Animations API, which
 * the CSP allows where a style attribute is not.
 */
export function settle(
  node: HTMLElement,
  key: string | null,
): { update: (next: string | null) => void; destroy: () => void } {
  let last: string | null = key;
  let running: Animation | null = null;
  return {
    update(next: string | null): void {
      if (Object.is(next, last)) return;
      last = next;
      const ms = tokenMs("--duration-base");
      if (ms <= 0) return;
      running?.cancel();
      running = animate(
        node,
        [
          { opacity: 0.7, translate: "0 4px" },
          { opacity: 1, translate: "0 0" },
        ],
        { duration: ms, easing: token("--ease") || "ease-out" },
      );
    },
    destroy(): void {
      running?.cancel();
    },
  };
}

/** Runs `node.animate`, falling back to the plain ease when the engine refuses a curve
 * (an older WebKit and `linear()`). Null without the Web Animations API. */
function animate(
  node: Element,
  frames: Keyframe[],
  options: KeyframeAnimationOptions,
): Animation | null {
  if (typeof node.animate !== "function") return null;
  try {
    return node.animate(frames, options);
  } catch {
    return node.animate(frames, {
      ...options,
      easing: token("--ease") || "ease-out",
    });
  }
}

/** Milliseconds between two waffle dots filling in: they fill in reading order. */
export const DOT_STAGGER_MS = 4;

/**
 * An action on a waffle's <svg>: the filled dots pop in, one after another in reading
 * order, when it first shows a reading and when the reading grows (only the new dots).
 * `filled` is how many dots are filled; the dots are the svg's first `<circle>`s.
 */
export function fillIn(
  node: SVGSVGElement,
  filled: number,
): { update: (next: number) => void } {
  let shown = 0;
  const run = (next: number): void => {
    const from = shown;
    shown = next;
    const ms = tokenMs("--duration-spring-pop");
    if (ms <= 0 || next <= from) return;
    const dots = node.querySelectorAll("circle");
    for (let i = from; i < next; i++) {
      const dot = dots[i];
      if (dot === undefined) break;
      animate(
        dot,
        [
          { scale: 0.4, opacity: 0.4 },
          { scale: 1, opacity: 1 },
        ],
        {
          duration: ms,
          delay: (i - from) * DOT_STAGGER_MS,
          easing: token("--ease-spring-pop"),
          fill: "backwards",
        },
      );
    }
  };
  run(filled);
  return { update: run };
}

/**
 * An action for a row that joins a list already on screen: it rises 8 px and fades in on
 * the firm spring (fb-rise-in's motion). `on` is false while the list first draws or is
 * being filtered, so only a row that really arrives moves.
 */
export function arrive(node: Element, on: boolean): void {
  if (!on) return;
  const ms = tokenMs("--duration-spring-firm");
  if (ms <= 0) return;
  animate(
    node,
    [
      { opacity: 0, translate: "0 8px" },
      { opacity: 1, offset: 0.4 },
      { opacity: 1, translate: "0 0" },
    ],
    { duration: ms, easing: token("--ease-spring-firm") },
  );
}
