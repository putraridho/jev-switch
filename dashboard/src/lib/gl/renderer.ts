// The WebGL adapter: two small shader programs and one shared sphere mesh draw a Picture.
// Orbs are lit per pixel (a wrapped key light for a soft terminator, a fill from below,
// Blinn-Phong specular, a fresnel rim, an underside darkening that stands in for ambient
// occlusion, emission, and fog with distance). Soft quads take their shape in the fragment
// shader: a gaussian glow, a ribbon soft across its width, or a crisp dot. Plain WebGL 1,
// so it runs on WebKitGTK and every GPU the app meets; no three.js, which alone is about
// twice the app's 70 KB script budget.

import {
  SOFT_STRIDE,
  sphereMesh,
  type Material,
  type Picture,
  type SoftPass,
} from "./geometry";
import { normalize, type Mat4, type Vec3, type View } from "./math";

const ORB_VERTEX = `attribute vec3 p;uniform mat4 m;uniform vec3 c;uniform float r;varying vec3 vn,vp;
void main(){vn=p;vp=c+p*r;gl_Position=m*vec4(vp,1.);}`;
const ORB_FRAGMENT = `precision highp float;varying vec3 vn,vp;
uniform vec3 base,eye,key,rimC,fogC;uniform float spec,gloss,rim,emis,amb,alpha;
void main(){vec3 N=normalize(vn);vec3 V=normalize(eye-vp);vec3 L=normalize(key);
float w=max((dot(N,L)+.45)/1.45,0.);float fill=max(dot(N,normalize(vec3(-.6,-.4,.5))),0.)*.18;
vec3 H=normalize(L+V);float s=pow(max(dot(N,H),0.),gloss)*spec;
float f=pow(1.-max(dot(N,V),0.),2.6)*rim;float ao=.72+.28*smoothstep(-1.,.6,N.y);
vec3 col=base*(amb+w*(1.-amb)+fill)*ao+vec3(1.,.97,.92)*s+rimC*f+base*emis;
col=mix(col,fogC,clamp((length(eye-vp)-18.)*.02,0.,.55));gl_FragColor=vec4(col*alpha,alpha);}`;
const SOFT_VERTEX = `attribute vec3 p;attribute vec2 uv;attribute vec4 c;uniform mat4 m;varying vec2 vu;varying vec4 vc;
void main(){vu=uv;vc=c;gl_Position=m*vec4(p,1.);}`;
const SOFT_FRAGMENT = `precision mediump float;varying vec2 vu;varying vec4 vc;uniform float mode,gain;
void main(){float a;vec2 q=vu*2.-1.;
if(mode<.5){float d=dot(q,q);a=exp(-d*3.6)*smoothstep(1.,.6,d);}
else if(mode<1.5){a=smoothstep(1.,.15,abs(q.y));}
else{a=smoothstep(1.,.7,length(q));}
gl_FragColor=vec4(vc.rgb,vc.a*a*gain);}`;

const KEY_LIGHT: Vec3 = normalize([-0.5, 1, 0.7]);
const MODE: Record<SoftPass["mode"], number> = { glow: 0, ribbon: 1, dot: 2 };
/** How strongly light (added) passes still show on a light ground, where adding light
 * would only wash out: they are laid on as ink at this share instead. */
const LIGHT_GROUND_GAIN = 0.35;

/** Whether a ground is light (the light theme's desk), by its relative luminance. */
export function lightGround(ground: Vec3 | null): boolean {
  if (ground === null) return false;
  return 0.2126 * ground[0] + 0.7152 * ground[1] + 0.0722 * ground[2] > 0.5;
}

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
  private readonly orb: Program;
  private readonly soft: Program;
  private readonly sphere: WebGLBuffer;
  private readonly sphereVertices: number;
  private readonly buffer: WebGLBuffer;

  private constructor(gl: WebGLRenderingContext, orb: Program, soft: Program) {
    this.gl = gl;
    this.orb = orb;
    this.soft = soft;
    const mesh = sphereMesh();
    this.sphere = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.sphere);
    gl.bufferData(gl.ARRAY_BUFFER, mesh, gl.STATIC_DRAW);
    this.sphereVertices = mesh.length / 3;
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
    const orb = compile(gl, ORB_VERTEX, ORB_FRAGMENT);
    const soft = compile(gl, SOFT_VERTEX, SOFT_FRAGMENT);
    if (orb === null || soft === null) return null;
    return new Renderer(gl, orb, soft);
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
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const light = lightGround(ground);
    for (const pass of picture.passes) {
      if (pass.kind === "orbs")
        for (const orb of pass.orbs)
          this.drawOrb(view, orb.centre, orb.radius, orb.material, picture.fog);
      else this.drawSoft(view.matrix, pass, light);
    }
  }

  /** Gives the GPU memory back at once instead of waiting for collection. */
  dispose(): void {
    this.gl.deleteBuffer(this.buffer);
    this.gl.deleteBuffer(this.sphere);
    this.gl.deleteProgram(this.orb.program);
    this.gl.deleteProgram(this.soft.program);
    this.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }

  private drawOrb(
    view: View,
    centre: Vec3,
    radius: number,
    material: Material,
    fog: Vec3,
  ): void {
    if (radius <= 0.01) return;
    const gl = this.gl;
    const o = this.orb;
    gl.useProgram(o.program);
    gl.enable(gl.DEPTH_TEST);
    const glass = material.alpha < 1;
    gl.depthMask(!glass);
    if (glass) {
      gl.enable(gl.BLEND);
      // The shader writes premultiplied colour.
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, this.sphere);
    const at = o.attribute("p");
    gl.enableVertexAttribArray(at);
    gl.vertexAttribPointer(at, 3, gl.FLOAT, false, 12, 0);
    gl.uniformMatrix4fv(o.uniform("m"), false, [...view.matrix]);
    gl.uniform3fv(o.uniform("c"), centre);
    gl.uniform1f(o.uniform("r"), radius);
    gl.uniform3fv(o.uniform("eye"), view.eye);
    gl.uniform3fv(o.uniform("key"), KEY_LIGHT);
    gl.uniform3fv(o.uniform("fogC"), fog);
    gl.uniform3fv(o.uniform("base"), material.base);
    gl.uniform3fv(o.uniform("rimC"), material.rimColour);
    gl.uniform1f(o.uniform("spec"), material.spec);
    gl.uniform1f(o.uniform("gloss"), material.gloss);
    gl.uniform1f(o.uniform("rim"), material.rim);
    gl.uniform1f(o.uniform("emis"), material.emission);
    gl.uniform1f(o.uniform("amb"), material.ambient);
    gl.uniform1f(o.uniform("alpha"), material.alpha);
    gl.drawArrays(gl.TRIANGLES, 0, this.sphereVertices);
    gl.disable(gl.BLEND);
    gl.depthMask(true);
  }

  private drawSoft(matrix: Mat4, pass: SoftPass, light: boolean): void {
    if (pass.data.length === 0) return;
    const gl = this.gl;
    const o = this.soft;
    gl.useProgram(o.program);
    gl.enable(gl.BLEND);
    // Colour by source alpha (added, for light, on a dark ground); alpha accumulates as
    // coverage, so a transparent canvas lays over the page at the strength it was drawn.
    const adding = pass.additive && !light;
    gl.blendFuncSeparate(
      gl.SRC_ALPHA,
      adding ? gl.ONE : gl.ONE_MINUS_SRC_ALPHA,
      gl.ONE,
      gl.ONE_MINUS_SRC_ALPHA,
    );
    if (pass.depth) gl.enable(gl.DEPTH_TEST);
    else gl.disable(gl.DEPTH_TEST);
    gl.depthMask(false);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array(pass.data),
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
    gl.uniform1f(o.uniform("mode"), MODE[pass.mode]);
    gl.uniform1f(
      o.uniform("gain"),
      pass.additive && light ? LIGHT_GROUND_GAIN : 1,
    );
    gl.drawArrays(gl.TRIANGLES, 0, pass.data.length / SOFT_STRIDE);
    // Leave only what the orb program reads enabled.
    for (const a of layout) {
      const at = o.attribute(a.name);
      if (at >= 0) gl.disableVertexAttribArray(at);
    }
    gl.depthMask(true);
    gl.disable(gl.BLEND);
  }
}
