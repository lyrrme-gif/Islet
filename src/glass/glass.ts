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
// x = bottom corner roundness, y = shoulder size (attached look only), z = 1 when attached (flat top with shoulders), 0 when floating (all corners round).
uniform vec3 shape;
// The smoothed cursor: x, y in canvas CSS pixels, z = how strongly the glass swells toward it (0 to 1).
uniform vec3 bul;
// 0 = glass, 1 = frost (black island, only the bottom part is glass).
uniform float frost;

// Distance from a point to the island's body (a box with round corners): negative inside, positive outside.
float sdBody(vec2 p) {
  // Position relative to the box centre.
  vec2 c = vec2(box.x, box.y + box.w * 0.5);
  vec2 q = p - c;
  // Corner roundness: the top corners are round only when floating.
  float rr = (q.y < 0.0) ? shape.x * (1.0 - shape.z) : shape.x;
  vec2 d = abs(q) - vec2(box.z * 0.5 - rr, box.w * 0.5 - rr);
  return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - rr;
}

// The flared shoulder piece at the top corner (a little square with a quarter circle cut out of it). It is drawn for the right side; the left side is its mirror. Positive outside, negative inside.
float sdShoulder(vec2 p) {
  float s = shape.y;
  // Mirror so only the right shoulder has to be described; y counted from the top of the island.
  vec2 a = vec2(abs(p.x - box.x), p.y - box.y);
  // The little square next to the body. It reaches one shoulder INTO the body, so no false edge appears where the two meet.
  vec2 bc = vec2(box.z * 0.5, s * 0.5);
  vec2 bd = abs(a - bc) - vec2(s, s * 0.5);
  float sb = length(max(bd, 0.0)) + min(max(bd.x, bd.y), 0.0);
  // The quarter circle that is cut out of it: we keep what is outside the circle.
  float disc = s - length(a - vec2(box.z * 0.5 + s, s));
  return max(sb, disc);
}

// The whole island outline: the body plus, when attached, the two flared shoulders.
float sdShape(vec2 p) {
  float m = sdBody(p);
  if (shape.z > 0.5 && shape.y > 0.5) m = min(m, sdShoulder(p));
  return m;
}

// The outline with the cursor pull. The body's edge swells OUT toward the cursor like a drop (up to 16 px, spread about 40 px). Each shoulder is NOT bent: it is moved sideways as one fixed piece by the pull measured at its own middle, so it keeps its exact shape and follows the pull.
float sdBent(vec2 p) {
  vec2 dd = p - bul.xy;
  float d = sdBody(p) - bul.z * 16.0 * exp(-dot(dd, dd) / (2.0 * 40.0 * 40.0));
  if (shape.z > 0.5 && shape.y > 0.5) {
    // Which side this dot is on (-1 = left shoulder, 1 = right shoulder).
    float side = (p.x < box.x) ? -1.0 : 1.0;
    // The middle of that shoulder, and how strong the pull is there.
    vec2 anchor = vec2(box.x + side * (box.z * 0.5 + shape.y * 0.5), box.y + shape.y * 0.5);
    vec2 ad = anchor - bul.xy;
    float pull = bul.z * 16.0 * exp(-dot(ad, ad) / (2.0 * 40.0 * 40.0));
    // Slide the whole shoulder outward by that pull (the same for every dot of it).
    d = min(d, sdShoulder(p - vec2(side * pull, 0.0)));
  }
  return d;
}

// One look at the desktop picture, with blue / red fixed.
vec3 look(vec2 at) {
  return texture2D(tex, clamp(at, 0.0, 1.0)).bgr;
}

void main() {
  // This dot in CSS pixels.
  vec2 p = uv * size;
  // How far this dot is from the (bent) island edge: negative inside.
  float d = sdBent(p);
  // The island itself: fully there inside, a soft one-pixel edge, nothing outside.
  float alpha = 1.0 - smoothstep(-0.6, 0.6, d);
  if (alpha <= 0.0) {
    gl_FragColor = vec4(0.0);
    return;
  }
  // The direction pointing OUT of the island at this dot.
  vec2 g = normalize(vec2(sdBent(p + vec2(1.0, 0.0)) - d, sdBent(p + vec2(0.0, 1.0)) - d) + 1e-5);
  // How much the glass swells here: strongest at the cursor, fading over about 60 px.
  vec2 cd = p - bul.xy;
  float f = bul.z * exp(-dot(cd, cd) / (2.0 * 60.0 * 60.0));
  // Frost: 0 at the top part (black), 1 at the bottom part (glass). Glass: 1 everywhere.
  float bottom = smoothstep(box.y + box.w * 0.55, box.y + box.w * 0.9, p.y);
  float zone = mix(1.0, bottom, frost);
  // The curved border: it bends the picture inward near the edge, wider where the glass swells.
  float edge = 24.0 * (1.0 + 0.7 * f);
  float rimF = smoothstep(-edge, 0.0, d);
  float lens = pow(rimF, 1.5);
  vec2 shift = -g * lens * 18.0 * (1.0 + 0.7 * f);
  // The swell magnifies the picture around the cursor.
  vec2 at = (p + shift - cd * 0.22 * f) / size;
  // A little blur: rings of looks around the spot.
  float radiusPx = 3.0;
  vec3 sum = look(at);
  float n = 1.0;
  for (int i = 0; i < 8; i++) {
    float a = 6.2831853 * float(i) / 8.0;
    sum += look(at + vec2(cos(a), sin(a)) * radiusPx / size);
    sum += look(at + vec2(cos(a), sin(a)) * radiusPx * 0.5 / size);
    n += 2.0;
  }
  vec3 col = sum / n;
  // The colour is the desktop's own colour: no tint and no darkening (user, 2026-12-10).
  // A faint light rim along the edge, but NOT along the flat top of the attached island (that edge is the screen edge).
  float rimOn = (shape.z > 0.5) ? smoothstep(box.y + 1.0, box.y + 5.0, p.y) : 1.0;
  col += smoothstep(-3.0, 0.0, d) * 0.12 * rimOn;
  // Frost: the top part is plain black, only the bottom shows glass.
  col = mix(vec3(0.0), col, zone);
  // Premultiplied colour (the canvas has see-through parts).
  gl_FragColor = vec4(col * alpha, alpha);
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
// Stops the "listen" calls when the theme leaves glass.
let unlisten: (() => void) | null = null;
let unlistenCursor: (() => void) | null = null;
// The real cursor in window CSS pixels (Rust sends it as "cursor-pos", because the island window is click-through and gets no mouse events itself).
let mouseX = -9999;
let mouseY = -9999;
// The smoothed swell toward the cursor: position and strength (0 to 1), and the time of the last frame.
let bulgeX = 0;
let bulgeY = 0;
let bulgeK = 0;
let lastFrame = 0;
// How far outside the island (CSS pixels) the cursor still makes the glass swell.
const BULGE_REACH = 56;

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
  gl = canvas.getContext("webgl", { alpha: true, premultipliedAlpha: true, antialias: false });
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
  for (const name of ["tex", "size", "box", "shape", "bul", "frost"]) slot[name] = gl.getUniformLocation(program, name);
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

// One animation frame: ease the cursor swell, then draw the island (shape, swell, bend) on the canvas.
function frame(now: number): void {
  loopId = requestAnimationFrame(frame);
  if (!gl || !wrapper || !active || !shapePath || !islandEl) return;
  // Hide the glass until the first picture arrived.
  wrapper.style.visibility = hasPicture ? "visible" : "hidden";
  if (!hasPicture) return;
  // The island's box in CSS pixels, relative to the canvas (the canvas starts at the top of the window, centred).
  const rect = islandEl.getBoundingClientRect();
  const offsetX = (window.innerWidth - regionW) / 2;
  const centerX = rect.left + rect.width / 2 - offsetX;
  const radius = Math.min(parseFloat(getComputedStyle(islandEl).borderBottomLeftRadius) || 0, rect.height / 2, rect.width / 2);
  // The shoulder size now (it glides too): the outline is wider than the body by one shoulder on each side.
  const attached = document.documentElement.dataset.look !== "floating";
  const shoulder = attached ? Math.max(0, (shapePath.getBBox().width - rect.width) / 2) : 0;
  // The swell: strength 1 with the cursor inside the island, fading to 0 at 56 px away. The strength and the position follow the cursor with a little delay, like Lyra's.
  const dt = lastFrame ? Math.min(0.05, (now - lastFrame) / 1000) : 0.016;
  lastFrame = now;
  const mx = mouseX - offsetX;
  const outX = Math.max(rect.left - offsetX - mx, 0, mx - (rect.right - offsetX));
  const outY = Math.max(rect.top - mouseY, 0, mouseY - rect.bottom);
  const out = Math.hypot(outX, outY);
  const target = out >= BULGE_REACH ? 0 : 1 - out / BULGE_REACH;
  // Swelling in from nothing: start right under the cursor.
  if (bulgeK < 0.01 && target > 0) {
    bulgeX = mx;
    bulgeY = mouseY;
  }
  bulgeK += (target - bulgeK) * (1 - Math.exp(-dt / 0.09));
  if (bulgeK < 0.003 && target === 0) bulgeK = 0;
  if (bulgeK > 0) {
    bulgeX += (mx - bulgeX) * (1 - Math.exp(-dt / 0.06));
    bulgeY += (mouseY - bulgeY) * (1 - Math.exp(-dt / 0.06));
  }
  gl.viewport(0, 0, canvas!.width, canvas!.height);
  gl.uniform2f(slot.size, regionW, regionH);
  gl.uniform4f(slot.box, centerX, rect.top, rect.width, rect.height);
  gl.uniform3f(slot.shape, radius, shoulder, attached ? 1 : 0);
  gl.uniform3f(slot.bul, bulgeX, bulgeY, bulgeK);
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
    unlistenCursor?.();
    unlistenCursor = null;
    bulgeK = 0;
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
  listen<[number, number]>("cursor-pos", (event) => {
    mouseX = event.payload[0];
    mouseY = event.payload[1];
  })
    .then((stop) => {
      if (active) unlistenCursor = stop;
      else stop();
    })
    .catch(() => {});
  window.addEventListener("resize", placeRegion);
  loopId = requestAnimationFrame(frame);
}
