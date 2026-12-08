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
  private readonly program: Program;
  private readonly buffer: WebGLBuffer;

  private constructor(gl: WebGLRenderingContext, program: Program) {
    this.gl = gl;
    this.program = program;
    this.buffer = gl.createBuffer();
  }

  /** A renderer on `canvas`, or null without WebGL. `transparent` keeps the page behind. */
  static open(
    canvas: HTMLCanvasElement,
    transparent: boolean,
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
    return new Renderer(gl, program);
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
    const gl = this.gl;
    const ground = picture.ground;
    if (ground === null) gl.clearColor(0, 0, 0, 0);
    else gl.clearColor(ground[0], ground[1], ground[2], 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    for (const p of picture.passes) this.drawPass(view.matrix, p);
  }

  /** Gives the GPU memory back at once instead of waiting for collection. */
  dispose(): void {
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
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(p.data), gl.DYNAMIC_DRAW);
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
