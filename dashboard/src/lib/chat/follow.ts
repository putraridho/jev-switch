// Whether the transcript is at its latest output: what decides that the chat follows new
// turns as they arrive, and when the jump-to-latest button shows.

/** How close to the end (px) still counts as being at the latest output. */
export const NEAR_BOTTOM_PX = 48;

/** True when the scrolled box shows its end, within `NEAR_BOTTOM_PX`. */
export function nearBottom(
  scrollHeight: number,
  scrollTop: number,
  clientHeight: number,
): boolean {
  return scrollHeight - scrollTop - clientHeight <= NEAR_BOTTOM_PX;
}

/** How long after the reader's own wheel, key or touch a scroll up counts as theirs (ms). */
export const READER_SCROLL_MS = 600;

/** Whether `key`, pressed in the conversation, scrolls it up. */
export function keyScrollsUp(key: string, shift: boolean): boolean {
  return (
    key === "ArrowUp" ||
    key === "PageUp" ||
    key === "Home" ||
    (key === " " && shift)
  );
}
