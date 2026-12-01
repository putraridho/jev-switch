// A turn's reasoning, folded: the closing row says "8 thoughts ›" and opens them; while the
// turn streams, the latest thought shows on the Thinking row. And the rest of the closing
// row: how long the turn worked.

/** The reasoning split into thoughts (paragraphs), empty ones dropped. */
export function splitThoughts(text: string | null | undefined): string[] {
  if (text === null || text === undefined) return [];
  return text
    .split(/\n\s*\n/)
    .map((t) => t.trim())
    .filter((t) => t.length > 0);
}

/** The latest thought as one line, for the Thinking row ("" when there is none). */
export function latestThought(text: string | null | undefined): string {
  const last = splitThoughts(text).at(-1) ?? "";
  return last.replace(/\s+/g, " ").trim();
}

/** "1 thought", "8 thoughts". */
export function thoughtsLabel(count: number): string {
  return count === 1 ? "1 thought" : `${String(count)} thoughts`;
}

/** "42s", "3m 04s", "1h 02m": how long a turn worked. */
export function workedFor(ms: number): string {
  const total = Math.max(0, Math.round(ms / 1000));
  if (total < 60) return `${String(total)}s`;
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  if (minutes < 60)
    return `${String(minutes)}m ${String(seconds).padStart(2, "0")}s`;
  const hours = Math.floor(minutes / 60);
  return `${String(hours)}h ${String(minutes % 60).padStart(2, "0")}m`;
}
