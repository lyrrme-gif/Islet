// glass.ts: draws the Glass and Frost themes. The island is see-through: behind it we draw the live picture of the desktop (sent by Rust, see glassdxgi.rs), blurred and bent like a lens, and the island's own shape cuts it out.
//
// In plain words:
//   1. The page tells Rust which rectangle of the screen to copy (a strip at the top, around the island): glass_set_region.
//   2. Rust sends the event "glass:frame" when the picture behind the island changed. We fetch the raw pixels from http://glass.localhost/capture and put them on the graphics card as a texture.
//   3. A small program on the graphics card (the "shader" below) blurs that texture and bends it near the island's edge. For Frost it blurs more, adds a milky tint, and only the BOTTOM part gets the bend.
//   4. The canvas is cut to the island's current shape with clip-path, copied from the shape's animated outline every frame, so the glass glides together with the island.

// invoke calls a Rust command, listen hears a message from Rust.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

// The two glass themes.
type GlassTheme = "glass" | "frost";

// The vertex program: it only covers the whole canvas with two triangles and tells the fragment program where in the picture each dot is (uv: 0,0 = top-left, 1,1 = bottom-right).
const VERTEX = `
attribute vec2 a;
varying vec2 uv;
void main() {
  // The picture's top row must be the top of the canvas, so the y is flipped here.
  uv = vec2(a.x * 0.5 + 0.5, 0.5 - a.y * 0.5);
  gl_Position = vec4(a, 0.0, 1.0);
}`;

// The fragment program: it decides the colour of every dot of the canvas.
const FRAGMENT = `
precision mediump float;
varying vec2 uv;
// The desktop picture (blue and red are swapped, we fix that below).
uniform sampler2D tex;
// The canvas size in CSS pixels (the same area as the captured rectangle).
uniform vec2 size;
// The island box: its centre x, its top y, its width, its height (CSS pixels).
uniform vec4 box;
// The bottom corner roundness.
uniform float radius;
// 0 = glass, 1 = frost.
uniform float frost;

// Distance from a point to the island's rounded box: negative inside, positive outside.
float sdf(vec2 p) {
  // Position relative to the box centre.
  vec2 c = vec2(box.x, box.y + box.w * 0.5);
  vec2 q = abs(p - c) - vec2(box.z * 0.5 - radius, box.w * 0.5 - radius);
  // The standard rounded-box distance.
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

// One look at the desktop picture, with blue / red fixed.
vec3 look(vec2 at) {
  return texture2D(tex, clamp(at, 0.0, 1.0)).bgr;
}

void main() {
  // This dot in CSS pixels.
  vec2 p = uv * size;
  // How far this dot is from the island's edge (negative = inside).
  float d = sdf(p);
  // The direction pointing OUT of the island at this dot (the distance a tiny step to the right and down).
  vec2 g = normalize(vec2(sdf(p + vec2(1.0, 0.0)) - d, sdf(p + vec2(0.0, 1.0)) - d) + 1e-5);
  // How wide the bent border is.
  float edge = 24.0;
  float bend = smoothstep(-edge, 0.0, d);
  // Frost: only the bottom part of the island bends. 0 at the top, 1 near the bottom.
  float bottom = smoothstep(box.y + box.w * 0.55, box.y + box.w * 0.95, p.y);
  float lens = bend * mix(1.0, bottom, frost);
  // The picture is looked up from a spot pulled INWARD near the edge, so the border shows the desktop stretched like thick glass.
  vec2 shift = -g * lens * lens * 18.0;
  vec2 at = (p + shift) / size;
  // Blur: rings of looks around the spot. Frost blurs much more than glass.
  float radiusPx = mix(2.5, 9.0, frost);
  vec3 sum = look(at);
  float n = 1.0;
  for (int i = 0; i < 8; i++) {
    float a = 6.2831853 * float(i) / 8.0;
    sum += look(at + vec2(cos(a), sin(a)) * radiusPx / size);
    sum += look(at + vec2(cos(a), sin(a)) * radiusPx * 0.5 / size);
    n += 2.0;
  }
  vec3 col = sum / n;
  // A slight milky tint: a little for glass, clearly more for frost.
  col = mix(col, vec3(1.0), mix(0.05, 0.16, frost));
  // A little darker so the white text stays readable on a bright desktop.
  col *= mix(0.78, 0.7, frost);
  // A faint light rim along the very edge.
  float rim = smoothstep(-3.0, 0.0, d) * (1.0 - smoothstep(0.0, 1.0, d));
  col += rim * 0.18;
  gl_FragColor = vec4(col, 1.0);
}`;

// The things we keep between frames.
let wrapper: HTMLDivElement | null = null;
let canvas: HTMLCanvasElement | null = null;
let gl: WebGLRenderingContext | null = null;
let program: WebGLProgram | null = null;
let texture: WebGLTexture | null = null;
// The uniform "slots" of the fragment program (where we write the numbers).
const slot: Record<string, WebGLUniformLocation | null> = {};
// Which theme is drawn now (null = none, the loop is stopped).
let active: GlassTheme | null = null;
// The animation loop's id, so it can be stopped.
let loopId = 0;
// True when a new picture should be fetched, and true while a fetch is running (so two never run at once).
let wantPicture = false;
let fetching = false;
// True once at least one picture has been loaded.
let hasPicture = false;
// The size of the captured rectangle in CSS pixels.
let regionW = 0;
let regionH = 0;
// The island's shape outline and box, read each frame.
let shapePath: SVGPathElement | null = null;
let islandEl: HTMLElement | null = null;
// Stops the "listen" when the theme leaves glass.
let unlisten: (() => void) | null = null;

// Make one shader (a program part) from its text, or null when it fails to compile.
function compile(type: number, source: string): WebGLShader | null {
  const shader = gl!.createShader(type)!;
  gl!.shaderSource(shader, source);
  gl!.compileShader(shader);
  if (!gl!.getShaderParameter(shader, gl!.COMPILE_STATUS)) {
    console.error("glass shader:", gl!.getShaderInfoLog(shader));
    return null;
  }
  return shader;
}

// Build the wrapper, the canvas and the graphics program once.
function build(): boolean {
  if (gl) return true;
  // The wrapper sits where the island's shape sits (its top-middle corner), and is cut to the shape by clip-path.
  wrapper = document.createElement("div");
  wrapper.id = "glass";
  canvas = document.createElement("canvas");
  wrapper.appendChild(canvas);
  // Put it BEFORE the shape in the page, so the shape's see-through tint is drawn on top of the glass.
  const app = document.getElementById("app")!;
  app.insertBefore(wrapper, app.firstChild);
  shapePath = document.querySelector<SVGPathElement>("#notch-shape path");
  islandEl = document.getElementById("notch");
  // Ask for a graphics context.
  gl = canvas.getContext("webgl", { alpha: false, antialias: false });
  if (!gl) return false;
  const vs = compile(gl.VERTEX_SHADER, VERTEX);
  const fs = compile(gl.FRAGMENT_SHADER, FRAGMENT);
  if (!vs || !fs) return false;
  program = gl.createProgram()!;
  gl.attachShader(program, vs);
  gl.attachShader(program, fs);
  gl.linkProgram(program);
  gl.useProgram(program);
  // Two triangles that cover the whole canvas.
  const buffer = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, -1, 1, 1, -1, 1, 1]), gl.STATIC_DRAW);
  const a = gl.getAttribLocation(program, "a");
  gl.enableVertexAttribArray(a);
  gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
  // The texture that will hold the desktop picture.
  texture = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, texture);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  for (const name of ["tex", "size", "box", "radius", "frost"]) slot[name] = gl.getUniformLocation(program, name);
  gl.uniform1i(slot.tex, 0);
  return true;
}

// Choose the captured rectangle (a strip at the top, centred) and tell Rust. Also size the canvas to it.
function placeRegion(): void {
  if (!canvas) return;
  const dpr = window.devicePixelRatio || 1;
  // Wide enough for a big open island, tall enough for its height plus the gap.
  regionW = Math.min(window.innerWidth, 1100);
  regionH = Math.min(window.innerHeight, 420);
  // The canvas has one pixel per real screen dot, so the picture stays sharp.
  canvas.width = Math.round(regionW * dpr);
  canvas.height = Math.round(regionH * dpr);
  canvas.style.width = `${regionW}px`;
  canvas.style.height = `${regionH}px`;
  // The canvas starts at the middle of the window minus half its width.
  canvas.style.left = `${-regionW / 2}px`;
  // Rust wants the rectangle in real dots from the window's top-left corner.
  const x = Math.round(((window.innerWidth - regionW) / 2) * dpr);
  invoke("glass_set_region", { x, y: 0, w: canvas.width, h: canvas.height }).catch(() => {});
}

// Fetch the newest desktop picture from Rust and put it on the graphics card.
async function loadPicture(): Promise<void> {
  if (fetching || !gl) return;
  fetching = true;
  wantPicture = false;
  try {
    const response = await fetch("http://glass.localhost/capture", { cache: "no-store" });
    // 204 = no picture yet.
    if (response.status === 200) {
      const width = Number(response.headers.get("X-Width"));
      const height = Number(response.headers.get("X-Height"));
      const bytes = new Uint8Array(await response.arrayBuffer());
      if (width > 0 && height > 0 && bytes.length === width * height * 4) {
        gl.bindTexture(gl.TEXTURE_2D, texture);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
        hasPicture = true;
      }
    }
  } catch {
    // Not inside the app (plain browser) or Rust is not ready: keep the old picture.
  }
  fetching = false;
  // Another picture came in while we were busy: fetch again.
  if (wantPicture) void loadPicture();
}

// One animation frame: cut the glass to the island's shape and draw.
function frame(): void {
  loopId = requestAnimationFrame(frame);
  if (!gl || !wrapper || !active || !shapePath || !islandEl) return;
  // Copy the shape's CURRENT (gliding) outline, so the glass has exactly the island's shape.
  const d = getComputedStyle(shapePath).getPropertyValue("d");
  if (d && d !== "none") wrapper.style.clipPath = d;
  // Hide the glass until the first picture arrived (the see-through tint of the shape shows meanwhile).
  wrapper.style.visibility = hasPicture ? "visible" : "hidden";
  if (!hasPicture) return;
  // The island's box in CSS pixels, relative to the canvas.
  const rect = islandEl.getBoundingClientRect();
  const centerX = rect.left + rect.width / 2 - (window.innerWidth - regionW) / 2;
  const radius = Math.min(parseFloat(getComputedStyle(islandEl).borderBottomLeftRadius) || 0, rect.height / 2, rect.width / 2);
  gl.viewport(0, 0, canvas!.width, canvas!.height);
  gl.uniform2f(slot.size, regionW, regionH);
  gl.uniform4f(slot.box, centerX, rect.top, rect.width, rect.height);
  gl.uniform1f(slot.radius, radius);
  gl.uniform1f(slot.frost, active === "frost" ? 1 : 0);
  gl.drawArrays(gl.TRIANGLES, 0, 6);
}

// Switch the glass on for a theme ("glass" or "frost"), or off ("default" = the black theme).
export function setGlassTheme(theme: "default" | GlassTheme): void {
  if (theme === "default") {
    // Stop everything and tell Rust to stop copying the screen.
    active = null;
    cancelAnimationFrame(loopId);
    loopId = 0;
    unlisten?.();
    unlisten = null;
    hasPicture = false;
    window.removeEventListener("resize", placeRegion);
    if (wrapper) wrapper.style.visibility = "hidden";
    invoke("glass_set_enabled", { on: false }).catch(() => {});
    return;
  }
  if (!build()) {
    console.error("glass: WebGL is not available");
    return;
  }
  const wasActive = active !== null;
  active = theme;
  if (wasActive) return;
  // First switch-on: place the rectangle, start Rust's capture, listen for new pictures and start drawing.
  placeRegion();
  invoke("glass_set_enabled", { on: true }).catch(() => {});
  listen("glass:frame", () => {
    wantPicture = true;
    void loadPicture();
  })
    .then((stop) => {
      // If the theme was switched off while we were waiting, stop at once.
      if (active) unlisten = stop;
      else stop();
    })
    .catch(() => {});
  window.addEventListener("resize", placeRegion);
  loopId = requestAnimationFrame(frame);
}
