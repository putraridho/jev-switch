// Scroll regions the keyboard can reach (UI-06). WebKitGTK does not make a scroller
// focusable on its own, so a box whose content overflows gets tabindex 0 (and loses it when
// it stops overflowing); arrow keys and PgUp/PgDn then scroll it. Set from script because
// the markup cannot know whether the box overflows.

/** Svelte action: the node is a tab stop exactly while its content overflows it. */
export function keyboardScroll(node: HTMLElement): { destroy: () => void } {
  const update = (): void => {
    const overflows =
      node.scrollHeight > node.clientHeight + 1 ||
      node.scrollWidth > node.clientWidth + 1;
    node.tabIndex = overflows ? 0 : -1;
  };
  update();
  if (typeof ResizeObserver === "undefined") {
    return { destroy: () => undefined };
  }
  const observer = new ResizeObserver(update);
  observer.observe(node);
  for (const child of node.children) observer.observe(child);
  return {
    destroy() {
      observer.disconnect();
    },
  };
}
