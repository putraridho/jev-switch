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

/** A token's duration in milliseconds, read from the document (0 outside a browser). */
export function tokenMs(name: string): number {
  if (typeof document === "undefined" || typeof getComputedStyle !== "function")
    return 0;
  return parseDuration(
    getComputedStyle(document.documentElement).getPropertyValue(name),
  );
}
