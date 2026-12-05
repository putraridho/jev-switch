// The WebGL adapter: compiles two tiny shader programs (lit triangles; unlit lines and round
// points) and draws a Frame. Plain WebGL 1, so it runs on WebKitGTK and every GPU the app
// meets; no three.js, which alone is about twice the app's 70 KB script budget.

import { STRIDE, type Frame } from "./geometry";
import { normalize, type Mat4, type Vec3 } from "./math";

const LIT_VERTEX = `attribute vec3 p,n,c;uniform mat4 m;varying vec3 vn,vc;
void main(){gl_Position=m*vec4(p,1.);vn=n;vc=c;}`;
const LIT_FRAGMENT = `precision mediump float;varying vec3 vn,vc;uniform vec3 light;
void main(){float d=max(dot(normalize(vn),light),0.);gl_FragColor=vec4(vc*(.5+.5*d),1.);}`;
const FLAT_VERTEX = `attribute vec3 p,n,c;uniform mat4 m;uniform float size;varying vec3 vc;
void main(){gl_Position=m*vec4(p,1.);gl_PointSize=size;vc=c;}`;
const FLAT_FRAGMENT = `precision mediump float;varying vec3 vc;uniform float round,alpha;
void main(){float d=length(gl_PointCoord-.5);if(round>.5&&d>.5)discard;
gl_FragColor=vec4(vc,alpha*(round>.5?smoothstep(.5,.3,d):1.));}`;

const LIGHT: Vec3 = normalize([0.4, 1, 0.6]);

/** Whether this engine has WebGL at all (jsdom and some locked-down views do not). */
export function webglAvailable(): boolean {
  return typeof WebGLRenderingContext !== "undefined";
}

function compile(
  gl: WebGLRenderingContext,
  vertexSource: string,
  fragmentSource: string,
): WebGLProgram | null {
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
  return program;
}

export class Renderer {
  private readonly gl: WebGLRenderingContext;
  private readonly lit: WebGLProgram;
  private readonly flat: WebGLProgram;
  private readonly buffer: WebGLBuffer;

  private constructor(
    gl: WebGLRenderingContext,
    lit: WebGLProgram,
    flat: WebGLProgram,
    buffer: WebGLBuffer,
  ) {
    this.gl = gl;
    this.lit = lit;
    this.flat = flat;
    this.buffer = buffer;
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
      premultipliedAlpha: false,
    });
    if (gl === null) return null;
    const lit = compile(gl, LIT_VERTEX, LIT_FRAGMENT);
    const flat = compile(gl, FLAT_VERTEX, FLAT_FRAGMENT);
    if (lit === null || flat === null) return null;
    return new Renderer(gl, lit, flat, gl.createBuffer());
  }

  /** Sizes the drawing buffer to the canvas at the device pixel ratio (at most 2) and
   * returns that ratio. */
  fit(canvas: HTMLCanvasElement): number {
    const ratio = Math.min(window.devicePixelRatio || 1, 2);
    const width = Math.max(1, Math.round(canvas.clientWidth * ratio));
    const height = Math.max(1, Math.round(canvas.clientHeight * ratio));
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    this.gl.viewport(0, 0, width, height);
    return ratio;
  }

  /** Draws `frame` through `camera`, on `ground` or, when null, on transparent. */
  draw(frame: Frame, camera: Mat4, ground: Vec3 | null, ratio: number): void {
    const gl = this.gl;
    if (ground === null) gl.clearColor(0, 0, 0, 0);
    else gl.clearColor(ground[0], ground[1], ground[2], 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    this.batch(frame.triangles, this.lit, gl.TRIANGLES, camera, (p) => {
      gl.uniform3fv(gl.getUniformLocation(p, "light"), LIGHT);
    });
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    this.batch(frame.lines, this.flat, gl.LINES, camera, (p) => {
      gl.uniform1f(gl.getUniformLocation(p, "round"), 0);
      gl.uniform1f(gl.getUniformLocation(p, "alpha"), 1);
    });
    gl.depthMask(false);
    this.batch(frame.points, this.flat, gl.POINTS, camera, (p) => {
      gl.uniform1f(gl.getUniformLocation(p, "size"), frame.pointSize * ratio);
      gl.uniform1f(gl.getUniformLocation(p, "round"), 1);
      gl.uniform1f(gl.getUniformLocation(p, "alpha"), frame.pointAlpha);
    });
    gl.depthMask(true);
    gl.disable(gl.BLEND);
  }

  /** Gives the GPU memory back at once instead of waiting for collection. */
  dispose(): void {
    this.gl.deleteBuffer(this.buffer);
    this.gl.deleteProgram(this.lit);
    this.gl.deleteProgram(this.flat);
    this.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }

  private batch(
    data: readonly number[],
    program: WebGLProgram,
    mode: number,
    camera: Mat4,
    uniforms: (program: WebGLProgram) => void,
  ): void {
    if (data.length === 0) return;
    const gl = this.gl;
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(data), gl.DYNAMIC_DRAW);
    ["p", "n", "c"].forEach((name, i) => {
      const at = gl.getAttribLocation(program, name);
      if (at < 0) return;
      gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, 3, gl.FLOAT, false, STRIDE * 4, i * 12);
    });
    gl.uniformMatrix4fv(gl.getUniformLocation(program, "m"), false, [
      ...camera,
    ]);
    uniforms(program);
    gl.drawArrays(mode, 0, data.length / STRIDE);
  }
}
