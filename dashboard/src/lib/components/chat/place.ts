// Places a label on a 3D scene at a point on its canvas, kept inside the canvas's edges.
// Through the CSSOM: the CSP allows no style attribute.

export type Point = { x: number; y: number };

export function place(
  node: HTMLElement,
  at: Point,
): { update: (p: Point) => void } {
  const set = (p: Point): void => {
    const half = node.offsetWidth / 2 + 4;
    const width = node.parentElement?.clientWidth ?? 0;
    const x =
      width > 2 * half ? Math.min(width - half, Math.max(half, p.x)) : p.x;
    node.style.left = `${String(x)}px`;
    node.style.top = `${String(p.y)}px`;
  };
  set(at);
  return { update: set };
}
