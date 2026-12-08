import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DOT_STAGGER_MS, arrive, fillIn, settle } from "./motion";

/** A node whose animate() is recorded instead of run (jsdom has no animations). */
function recorder<T extends Element>(
  node: T,
): T & { calls: KeyframeAnimationOptions[] } {
  const calls: KeyframeAnimationOptions[] = [];
  const animate = vi.fn(
    (_frames: Keyframe[], options: KeyframeAnimationOptions) => {
      calls.push(options);
      return { cancel: vi.fn() };
    },
  );
  Object.defineProperty(node, "animate", { value: animate });
  return Object.assign(node, { calls });
}

function waffle(): SVGSVGElement & {
  dots: (SVGCircleElement & { calls: KeyframeAnimationOptions[] })[];
} {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  const dots = Array.from({ length: 100 }, () => {
    const c = recorder(
      document.createElementNS("http://www.w3.org/2000/svg", "circle"),
    );
    svg.appendChild(c);
    return c;
  });
  return Object.assign(svg, { dots });
}

describe("motion actions", () => {
  beforeEach(() => {
    const root = document.documentElement.style;
    root.setProperty("--duration-base", "200ms");
    root.setProperty("--duration-spring-pop", "462ms");
    root.setProperty("--duration-spring-firm", "325ms");
  });
  afterEach(() => {
    document.documentElement.removeAttribute("style");
  });

  it("settles content only when the key changes, never on the first value", () => {
    const node = recorder(document.createElement("div"));
    const action = settle(node, "/a");
    action.update("/a");
    expect(node.calls).toHaveLength(0);
    action.update("/b");
    expect(node.calls).toHaveLength(1);
    expect(node.calls[0]?.duration).toBe(200);
  });

  it("fills the waffle's dots in reading order, and only the new ones as it grows", () => {
    const svg = waffle();
    const action = fillIn(svg, 3);
    expect(svg.dots.slice(0, 3).map((d) => d.calls[0]?.delay)).toEqual([
      0,
      DOT_STAGGER_MS,
      2 * DOT_STAGGER_MS,
    ]);
    expect(svg.dots[3]?.calls).toHaveLength(0);
    action.update(5);
    expect(svg.dots[3]?.calls[0]?.delay).toBe(0);
    expect(svg.dots[0]?.calls).toHaveLength(1);
    action.update(2);
    expect(svg.dots[0]?.calls).toHaveLength(1);
  });

  it("moves an arriving row only when asked", () => {
    const still = recorder(document.createElement("li"));
    arrive(still, false);
    expect(still.calls).toHaveLength(0);
    const moving = recorder(document.createElement("li"));
    arrive(moving, true);
    expect(moving.calls[0]?.duration).toBe(325);
  });

  it("does nothing under reduced motion (a zero duration)", () => {
    document.documentElement.style.setProperty("--duration-base", "0ms");
    document.documentElement.style.setProperty("--duration-spring-pop", "0ms");
    const node = recorder(document.createElement("div"));
    settle(node, "/a").update("/b");
    expect(node.calls).toHaveLength(0);
    const svg = waffle();
    fillIn(svg, 10);
    expect(svg.dots[0]?.calls).toHaveLength(0);
  });
});
