import { afterEach, describe, expect, it, vi } from "vitest";
import { Renderer } from "./renderer";
import type { Picture } from "./geometry";
import { viewFrom } from "./math";

/** What a fake WebGL call answers: a location, an object it made, or nothing. */
type GlAnswer = number | { made: string } | null;
/** A WebGL context as the fake records it: constants are 0, every method is recorded. */
type FakeGl = Record<string, number | (() => GlAnswer)>;

/** A WebGL context that records which calls were made. The canvas hands it out through
 * a redefined `getContext`, so it never has to pass for the real type. */
function fakeGl(): { gl: FakeGl; calls: string[] } {
  const calls: string[] = [];
  const empty: FakeGl = {};
  const gl = new Proxy<FakeGl>(empty, {
    get: (_target, key): number | (() => GlAnswer) => {
      const name = typeof key === "string" ? key : "";
      if (name.toUpperCase() === name) return 0;
      return (): GlAnswer => {
        calls.push(name);
        if (name === "getAttribLocation") return -1;
        if (name.startsWith("create")) return { made: name };
        if (name === "getUniformLocation") return { made: name };
        return null;
      };
    },
  });
  return { gl, calls };
}

/** Stands in for the browser's WebGL global, whose presence the renderer checks. */
class WebGlPresent {
  readonly present = true;
}

const picture: Picture = { ground: null, passes: [{ data: [] }] };
const view = viewFrom([0, 0, 5], [0, 0, 0], 1, 0.6);

describe("Renderer and a lost GPU context", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("stops drawing while the context is lost and draws again once it is back", () => {
    vi.stubGlobal("WebGLRenderingContext", WebGlPresent);
    const fake = fakeGl();
    const calls = fake.calls;
    const canvas = document.createElement("canvas");
    Object.defineProperty(canvas, "getContext", { value: () => fake.gl });
    const restored = vi.fn();
    const renderer = Renderer.open(canvas, false, restored);
    if (renderer === null) throw new Error("no renderer");
    renderer.draw(picture, view);
    expect(calls.filter((c) => c === "clear")).toHaveLength(1);

    const lost = new Event("webglcontextlost", { cancelable: true });
    canvas.dispatchEvent(lost);
    expect(lost.defaultPrevented).toBe(true);
    expect(renderer.isLost).toBe(true);
    renderer.draw(picture, view);
    expect(calls.filter((c) => c === "clear")).toHaveLength(1);

    const programs = calls.filter((c) => c === "createProgram").length;
    canvas.dispatchEvent(new Event("webglcontextrestored"));
    expect(calls.filter((c) => c === "createProgram")).toHaveLength(
      programs + 1,
    );
    expect(restored).toHaveBeenCalledOnce();
    renderer.draw(picture, view);
    expect(calls.filter((c) => c === "clear")).toHaveLength(2);
    renderer.dispose();
  });
});
