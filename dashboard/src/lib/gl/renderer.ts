// The WebGL adapter: one small shader program draws a Picture. Every quad is shaped in
// the fragment shader into a crisp dot, or (its uv shifted by HOLLOW_SHIFT) a ring: the
// waffle's filled and empty cells. Plain WebGL 1, so it runs on WebKitGTK and every GPU
// the app meets; no three.js, which alone is about twice the app's 70 KB script budget.

import { HOLLOW_SHIFT, SOFT_STRIDE, type Pass, type Picture } from "./geometry";
import type { Mat4, View } from "./math";

const VERTEX = `attribute vec3 p;attribute vec2 uv;attribute vec4 c;uniform mat4 m;varying vec2 vu;varying vec4 vc;
void main(){vu=uv;vc=c;gl_Position=m*vec4(p,1.);}`;
// A dot is solid to 0.8 of its quad and softens over the last fifth (anti-aliasing); a
// ring keeps a band between 0.58 and 0.86, about the waffle's 1 px outline at dot size.
const FRAGMENT = `precision mediump float;varying vec2 vu;varying vec4 vc;
void main(){float h=step(${HOLLOW_SHIFT.toFixed(1)}-.5,vu.x);vec2 q=(vu-vec2(h*${HOLLOW_SHIFT.toFixed(1)},0.))*2.-1.;float d=length(q);
float a=mix(smoothstep(1.,.8,d),smoothstep(.98,.86,d)*smoothstep(.5,.62,d),h);
gl_FragColor=vec4(vc.rgb,vc.a*a);}`;

/** Whether this engine has WebGL at all (jsdom and some locked-down views do not). */
export function webglAvailable(): boolean {
  return typeof WebGLRenderingContext !== "undefined";
}

type Program = {
  program: WebGLProgram;
  attribute: (name: string) => number;
  uniform: (name: string) => WebGLUniformLocation | null;
};

function compile(
  gl: WebGLRenderingContext,
  vertexSource: string,
  fragmentSource: string,
): Program | null {
  const program = gl.createProgram();
  const stages: readonly { type: number; source: string }[] = [
    { type: gl.VERTEX_SHADER, source: vertexSource },
    { type: gl.FRAGMENT_SHADER, source: fragmentSource },
  ];
  for (const stage of stages) {
    const shader = gl.createShader(stage.type);
    if (shader === null) return null;
    gl.shaderSource(shader, stage.source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  // A program that fails to link draws nothing, which is the right failure for a picture.
  gl.linkProgram(program);
  const uniforms = new Map<string, WebGLUniformLocation | null>();
  return {
    program,
    attribute: (name) => gl.getAttribLocation(program, name),
    uniform: (name) => {
      if (!uniforms.has(name))
        uniforms.set(name, gl.getUniformLocation(program, name));
      return uniforms.get(name) ?? null;
    },
  };
}

export class Renderer {
  private readonly gl: WebGLRenderingContext;
  private readonly canvas: HTMLCanvasElement;
  private program: Program;
  private buffer: WebGLBuffer;
  /** One vertex array reused every frame, grown as needed (no garbage per frame). */
  private scratch = new Float32Array(0);
  /** The GPU dropped the context (sleep, a driver reset): nothing draws until it is back. */
  private lost = false;
  private readonly onLost = (event: Event): void => {
    // Without this the browser never gives the context back.
    event.preventDefault();
    this.lost = true;
  };
  private readonly onRestored = (): void => {
    const program = compile(this.gl, VERTEX, FRAGMENT);
    if (program === null) return;
    this.program = program;
    this.buffer = this.gl.createBuffer();
    this.lost = false;
    this.restored?.();
  };

  private readonly restored: (() => void) | undefined;

  private constructor(
    gl: WebGLRenderingContext,
    program: Program,
    canvas: HTMLCanvasElement,
    restored: (() => void) | undefined,
  ) {
    this.restored = restored;
    this.gl = gl;
    this.canvas = canvas;
    this.program = program;
    this.buffer = gl.createBuffer();
    canvas.addEventListener("webglcontextlost", this.onLost);
    canvas.addEventListener("webglcontextrestored", this.onRestored);
  }

  /** A renderer on `canvas`, or null without WebGL. `transparent` keeps the page behind.
      `restored` is called when the GPU gives a lost context back, to draw again. */
  static open(
    canvas: HTMLCanvasElement,
    transparent: boolean,
    restored?: () => void,
  ): Renderer | null {
    if (!webglAvailable()) return null;
    const gl = canvas.getContext("webgl", {
      alpha: transparent,
      antialias: true,
      premultipliedAlpha: true,
    });
    if (gl === null) return null;
    const program = compile(gl, VERTEX, FRAGMENT);
    if (program === null) return null;
    return new Renderer(gl, program, canvas, restored);
  }

  /** Whether the context is gone for now (the caller may skip work). */
  get isLost(): boolean {
    return this.lost;
  }

  /** Sizes the drawing buffer to the canvas at the device pixel ratio (at most 2). */
  fit(canvas: HTMLCanvasElement): void {
    const ratio = Math.min(window.devicePixelRatio || 1, 2);
    const width = Math.max(1, Math.round(canvas.clientWidth * ratio));
    const height = Math.max(1, Math.round(canvas.clientHeight * ratio));
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    this.gl.viewport(0, 0, width, height);
  }

  /** Draws `picture` through `view`. */
  draw(picture: Picture, view: View): void {
    if (this.lost) return;
    const gl = this.gl;
    const ground = picture.ground;
    if (ground === null) gl.clearColor(0, 0, 0, 0);
    else gl.clearColor(ground[0], ground[1], ground[2], 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    for (const p of picture.passes) this.drawPass(view.matrix, p);
  }

  /** Gives the GPU memory back at once instead of waiting for collection. */
  dispose(): void {
    this.canvas.removeEventListener("webglcontextlost", this.onLost);
    this.canvas.removeEventListener("webglcontextrestored", this.onRestored);
    this.gl.deleteBuffer(this.buffer);
    this.gl.deleteProgram(this.program.program);
    this.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }

  private drawPass(matrix: Mat4, p: Pass): void {
    if (p.data.length === 0) return;
    const gl = this.gl;
    const o = this.program;
    gl.useProgram(o.program);
    gl.enable(gl.BLEND);
    // Colour by source alpha; alpha accumulates as coverage, so a transparent canvas lays
    // over the page at the strength it was drawn. Marks cover in the order given, or, in a
    // glow pass, add their light to what is under them.
    gl.blendFuncSeparate(
      gl.SRC_ALPHA,
      p.glow === true ? gl.ONE : gl.ONE_MINUS_SRC_ALPHA,
      gl.ONE,
      gl.ONE_MINUS_SRC_ALPHA,
    );
    gl.disable(gl.DEPTH_TEST);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    if (this.scratch.length < p.data.length)
      this.scratch = new Float32Array(
        Math.max(p.data.length, this.scratch.length * 2),
      );
    this.scratch.set(p.data);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      this.scratch.subarray(0, p.data.length),
      gl.DYNAMIC_DRAW,
    );
    const layout: readonly { name: string; size: number; offset: number }[] = [
      { name: "p", size: 3, offset: 0 },
      { name: "uv", size: 2, offset: 12 },
      { name: "c", size: 4, offset: 20 },
    ];
    for (const a of layout) {
      const at = o.attribute(a.name);
      if (at < 0) continue;
      gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(
        at,
        a.size,
        gl.FLOAT,
        false,
        SOFT_STRIDE * 4,
        a.offset,
      );
    }
    gl.uniformMatrix4fv(o.uniform("m"), false, [...matrix]);
    gl.drawArrays(gl.TRIANGLES, 0, p.data.length / SOFT_STRIDE);
    gl.disable(gl.BLEND);
  }
}
