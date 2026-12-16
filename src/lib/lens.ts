// Draws liquid glass: the picture behind the dock, bent at the rim of every glass
// surface the way a thick pane would bend it.
//
// The backend sends the strip of screen under the glass at half size, about thirty
// times a second while the screen is busy (see shell/lens.rs). The rest happens here on
// the graphics card. Each surface is one rounded box, and each of its pixels looks up
// the picture a little further in than where it sits, more so the closer to the rim.

import { backend } from "./backend";
import { dock } from "./state.svelte";

const VERTEX = `#version 300 es
void main() {
  // one triangle over everything; the scissor box cuts it down to the surface
  vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}`;

// All positions are window pixels, counted from the top left like the page counts them.
const FRAGMENT = `#version 300 es
precision highp float;

uniform sampler2D picture;
uniform vec2 pictureOrigin;
uniform vec2 pictureSpan;
uniform vec4 box;
uniform float radius;
uniform float canvasHeight;
uniform float unit;
uniform float smoke;
out vec4 colour;

// how far outside the rounded box a point is; negative inside
float outside(vec2 p, vec2 halfSize, float r) {
  vec2 q = abs(p) - halfSize + r;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

vec3 seen(vec2 at) {
  vec2 uv = clamp((at - pictureOrigin) / pictureSpan, 0.0, 1.0);
  return textureLod(picture, uv, 1.5).bgr;
}

// the smaller copies of the picture do most of the blurring, four more looks hide their grain
vec3 soft(vec2 at) {
  float reach = 3.0 * unit;
  return seen(at) * 0.4
    + seen(at + vec2(reach, reach)) * 0.15
    + seen(at + vec2(-reach, reach)) * 0.15
    + seen(at + vec2(reach, -reach)) * 0.15
    + seen(at + vec2(-reach, -reach)) * 0.15;
}

void main() {
  vec2 at = vec2(gl_FragCoord.x, canvasHeight - gl_FragCoord.y);
  vec2 halfSize = box.zw * 0.5;
  vec2 p = at - (box.xy + halfSize);
  float r = min(radius, min(halfSize.x, halfSize.y));
  float d = outside(p, halfSize, r);
  float cover = clamp(0.5 - d, 0.0, 1.0);
  if (cover <= 0.0) discard;

  // which way is out, from how the distance changes around this pixel
  vec2 away = normalize(vec2(
    outside(p + vec2(1.0, 0.0), halfSize, r) - outside(p - vec2(1.0, 0.0), halfSize, r),
    outside(p + vec2(0.0, 1.0), halfSize, r) - outside(p - vec2(0.0, 1.0), halfSize, r)) + 1e-5);

  // 1 at the edge, 0 where the pane has become flat
  float bezel = min(22.0 * unit, min(halfSize.x, halfSize.y));
  float rim = 1.0 - clamp(-d / bezel, 0.0, 1.0);
  float bend = rim * rim * rim;
  vec2 pull = away * bend * 30.0 * unit;

  // a thick edge shows what lies further in, and splits the colours a little doing it
  vec3 through = vec3(soft(at - pull * 0.9).r, soft(at - pull).g, soft(at - pull * 1.1).b);

  float grey = dot(through, vec3(0.299, 0.587, 0.114));
  through = mix(vec3(grey), through, 1.3);
  through = mix(through, vec3(0.063, 0.071, 0.078), smoke);

  // light from the upper left catches one side of the rim and leaves the other in shade
  float lit = max(dot(away, normalize(vec2(-0.5, -1.0))), 0.0);
  float shade = max(dot(away, normalize(vec2(0.5, 1.0))), 0.0);
  through += bend * (0.06 + 0.2 * lit);
  through *= 1.0 - bend * 0.3 * shade;

  colour = vec4(clamp(through, 0.0, 1.0) * cover, cover);
}`;

interface Surface {
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
}

function surfaces(scale: number): Surface[] {
  const found: Surface[] = [];
  for (const el of document.querySelectorAll<HTMLElement>("[data-glass]")) {
    const box = el.getBoundingClientRect();
    if (box.width < 1 || box.height < 1) continue;
    const radius = parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0;
    // half a pixel in, like the blur: the edge then sits under the rim the page draws
    found.push({
      x: box.left * scale + 0.5,
      y: box.top * scale + 0.5,
      width: box.width * scale - 1,
      height: box.height * scale - 1,
      radius: Math.max(radius * scale - 0.5, 0),
    });
  }
  return found;
}

function compile(gl: WebGL2RenderingContext): WebGLProgram | null {
  const program = gl.createProgram();
  for (const [kind, source] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, FRAGMENT],
  ] as const) {
    const shader = gl.createShader(kind)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      console.error(gl.getShaderInfoLog(shader));
      return null;
    }
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  return gl.getProgramParameter(program, gl.LINK_STATUS) ? program : null;
}

/** Starts drawing on `canvas`, which should cover the window. Returns how to stop. */
export function startLens(canvas: HTMLCanvasElement): () => void {
  const gl = canvas.getContext("webgl2", { alpha: true, premultipliedAlpha: true, antialias: false, depth: false });
  const program = gl && compile(gl);
  if (!gl || !program) return () => {};

  const at = (name: string) => gl.getUniformLocation(program, name);
  const where = {
    pictureOrigin: at("pictureOrigin"),
    pictureSpan: at("pictureSpan"),
    box: at("box"),
    radius: at("radius"),
    canvasHeight: at("canvasHeight"),
    unit: at("unit"),
    smoke: at("smoke"),
  };
  gl.useProgram(program);
  gl.bindVertexArray(gl.createVertexArray());
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.enable(gl.SCISSOR_TEST);

  let serial = 0;
  let origin = [0, 0];
  let span = [1, 1];
  let stale = true;
  let drawn = "";
  let asking = false;
  let asked = 0;
  let changed = performance.now();
  let frame = 0;
  let stopped = false;

  async function ask(): Promise<void> {
    asking = true;
    try {
      const reply = await backend.lensFrame(serial);
      if (stopped) return;
      const view = new DataView(reply);
      if (reply.byteLength < 24) {
        // nothing new, or nothing at all: the backend lost sight of the screen
        if (view.getUint32(0, true) === 0) dock.lens = false;
        return;
      }
      serial = view.getUint32(0, true);
      const width = view.getUint32(12, true);
      const height = view.getUint32(16, true);
      const shrink = view.getUint32(20, true);
      origin = [view.getInt32(4, true), view.getInt32(8, true)];
      span = [width * shrink, height * shrink];
      gl!.texImage2D(gl!.TEXTURE_2D, 0, gl!.RGBA8, width, height, 0, gl!.RGBA, gl!.UNSIGNED_BYTE, new Uint8Array(reply, 24));
      gl!.generateMipmap(gl!.TEXTURE_2D);
      stale = true;
      changed = performance.now();
      dock.lens = true;
    } catch {
      dock.lens = false;
    } finally {
      asking = false;
    }
  }

  function draw(): void {
    const scale = window.devicePixelRatio || 1;
    const width = Math.round(window.innerWidth * scale);
    const height = Math.round(window.innerHeight * scale);
    const panes = dock.lens ? surfaces(scale) : [];
    const key = JSON.stringify([panes, width, height, dock.settings.tint]);
    if (!stale && key === drawn) return;
    stale = false;
    drawn = key;

    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    gl!.viewport(0, 0, width, height);
    gl!.scissor(0, 0, width, height);
    gl!.clearColor(0, 0, 0, 0);
    gl!.clear(gl!.COLOR_BUFFER_BIT);

    gl!.uniform2f(where.pictureOrigin, origin[0], origin[1]);
    gl!.uniform2f(where.pictureSpan, span[0], span[1]);
    gl!.uniform1f(where.canvasHeight, height);
    gl!.uniform1f(where.unit, scale);
    // the same darkness the blur gets from the backdrop window
    gl!.uniform1f(where.smoke, (dock.settings.tint * 190 + 24) / 255);
    for (const pane of panes) {
      const left = Math.max(Math.floor(pane.x) - 1, 0);
      const top = Math.max(Math.floor(pane.y) - 1, 0);
      const right = Math.min(Math.ceil(pane.x + pane.width) + 1, width);
      const bottom = Math.min(Math.ceil(pane.y + pane.height) + 1, height);
      if (right <= left || bottom <= top) continue;
      gl!.scissor(left, height - bottom, right - left, bottom - top);
      gl!.uniform4f(where.box, pane.x, pane.y, pane.width, pane.height);
      gl!.uniform1f(where.radius, pane.radius);
      gl!.drawArrays(gl!.TRIANGLES, 0, 3);
    }
  }

  function tick(now: number): void {
    if (stopped) return;
    frame = requestAnimationFrame(tick);
    // ask less often once the screen has been still for a while
    const pause = now - changed > 1500 ? 120 : 33;
    if (!asking && now - asked >= pause) {
      asked = now;
      void ask();
    }
    draw();
  }
  frame = requestAnimationFrame(tick);

  return () => {
    stopped = true;
    cancelAnimationFrame(frame);
    dock.lens = false;
    gl.getExtension("WEBGL_lose_context")?.loseContext();
  };
}
