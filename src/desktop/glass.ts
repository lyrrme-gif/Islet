// glass.ts: LIQUID GLASS. It bends and frosts a still picture of the desktop inside any white shape ("the mask").
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { drawWallpaper } from "./film"; // paints the wallpaper video onto a patch

const VERTEX = "attribute vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }"; // one triangle over the whole window
// The colour of every dot: the SAME glass as the island's Glass theme (src/glass/glass.ts): keep the numbers the same.
const PIXEL = `precision mediump float;
uniform sampler2D pic, mask, field; uniform vec2 size, at, picSize; uniform float ratio, edge; // pictures, window size and place, screen scale, rim width
vec3 look(vec2 p) { return texture2D(pic, (at + p) / picSize).rgb; } // one dot of the desktop picture
uniform float bend, soft; // how far the rim pulls the picture, and how wide the blur is (page pixels)
uniform float see; // 1 = transparent: no bending, only a faint body and the rim
uniform float frost; // 1 = frost: black on top, glass at the bottom
uniform vec3 swell; // the water edge: the cursor's place in this window + how strong (0 = off)
// Distance to the card's border (below 0 inside), pushed out toward the cursor like water. Same card as shapes.ts: 10 from each side, corners 28.
float card(vec2 p) {
  vec2 q = abs(p - size * 0.5) - (size * 0.5 - 38.0 * ratio);
  float away = length(p - swell.xy) / (40.0 * ratio); // how far from the cursor
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - 28.0 * ratio - swell.z * 8.0 * ratio * exp(-0.5 * away * away);
}
void main(){
  vec2 px = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y), uv = px / size; // this dot, counted from the top
  float alpha = texture2D(mask, uv).a; // 1 inside the glass
  vec3 f = texture2D(field, uv).rgb; // distance to the border + the way out
  float d = -f.r * 32.0; // page pixels, negative inside
  vec2 g = f.gb * 2.0 - 1.0; // points out of the shape
  if (swell.z > 0.0) { // the water edge: the shape is worked out here, so it can bulge
    float s = card(px);
    alpha = clamp(0.5 - s, 0.0, 1.0); d = s / ratio; // a soft edge, never pixelated
    g = normalize(vec2(card(px + vec2(1.0, 0.0)) - card(px - vec2(1.0, 0.0)), card(px + vec2(0.0, 1.0)) - card(px - vec2(0.0, 1.0))) + 0.00001);
  }
  float lens = pow(smoothstep(-edge, 0.0, d), 1.5); // the curved border
  vec2 p = px - g * lens * bend * ratio; // bend the picture inward near the edge
  vec3 sum = look(p); // a little blur: two rings of looks, 3 pixels wide
  for (int i = 0; i < 8; i++) {
    float a = 6.2831853 * float(i) / 8.0; vec2 ring = vec2(cos(a), sin(a)) * soft * ratio;
    sum += look(p + ring) + look(p + ring * 0.5);
  }
  vec3 c = sum / 17.0; // no tint, no brightening, no shadow
  c += smoothstep(-3.0, 0.0, d) * 0.12; // the faint light rim
  c = mix(vec3(0.0), c, mix(1.0, smoothstep(size.y * 0.45, size.y * 0.85, px.y), frost)); // frost: the top melts into black, as on the island
  gl_FragColor = vec4(c * alpha, alpha); // colour already multiplied by its cover
  if (see > 0.5) { float a = (0.22 + smoothstep(-3.0, 0.0, d) * 0.35) * alpha; gl_FragColor = vec4(vec3(smoothstep(-3.0, 0.0, d) * a), a); } // transparent: a light dark wash so white icons stay readable, and a bright rim
}`;

// For every dot of a shape: how far the border is and which way it lies (packed into the three colours of a picture).
function field(alpha: Uint8ClampedArray, w: number, h: number, ratio: number): Uint8Array {
  const far = 1e9, d = new Float32Array(w * h); // squared distances
  for (let i = 0; i < d.length; i++) d[i] = alpha[i * 4 + 3] > 127 ? far : 0; // inside is unknown, outside is 0
  const line = (start: number, step: number, n: number) => { // the classic exact distance pass along one row or column
    const f = new Float32Array(n), v = new Int32Array(n), z = new Float32Array(n + 1); // values, curve places, borders
    for (let q = 0; q < n; q++) f[q] = d[start + q * step]; // copy the line
    let k = 0; z[0] = -far; z[1] = far; // first curve
    for (let q = 1; q < n; q++) { // add the others
      let s = (f[q] + q * q - f[v[k]] - v[k] * v[k]) / (2 * (q - v[k])); // where two curves cross
      while (s <= z[k]) { k--; s = (f[q] + q * q - f[v[k]] - v[k] * v[k]) / (2 * (q - v[k])); } // drop hidden ones
      v[++k] = q; z[k] = s; z[k + 1] = far; // keep this one
    }
    k = 0;
    for (let q = 0; q < n; q++) { while (z[k + 1] < q) k++; d[start + q * step] = (q - v[k]) ** 2 + f[v[k]]; } // read the lowest curve
  };
  for (let x = 0; x < w; x++) line(x, w, h); // all columns
  for (let y = 0; y < h; y++) line(y * w, 1, w); // all rows
  for (let i = 0; i < d.length; i++) d[i] = Math.sqrt(d[i]); // real distances
  const soft = d.slice(); // smoothed, so the rim has no steps
  for (let i = w + 1; i < d.length - w - 1; i++) soft[i] = (d[i - w - 1] + d[i - w] + d[i - w + 1] + d[i - 1] + d[i] + d[i + 1] + d[i + w - 1] + d[i + w] + d[i + w + 1]) / 9; // average of 3 x 3
  const out = new Uint8Array(w * h * 4); // the packed picture
  for (let y = 2; y < h - 2; y++) for (let x = 2; x < w - 2; x++) { // every dot but the very border
    const i = y * w + x, gx = soft[i - 2] - soft[i + 2], gy = soft[i - 2 * w] - soft[i + 2 * w]; // slope, pointing outward
    const len = Math.hypot(gx, gy) || 1; // its length
    out.set([Math.min(soft[i] / ratio / 32, 1) * 255, (gx / len) * 127 + 128, (gy / len) * 127 + 128, 255], i * 4); // distance, way out
  }
  return out;
}

// Make the glass on one canvas. "shape" draws the white shapes, "move" says where the window is, "shoot" takes a new picture.
export function makeGlass(canvas: HTMLCanvasElement, frosted = false, clear = false, source = "desk_picture") {
  const gl = canvas.getContext("webgl", { premultipliedAlpha: true, preserveDrawingBuffer: true })!; // the graphics card
  const program = gl.createProgram()!; // the two small programs together
  for (const [type, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, PIXEL]] as const) { // build both
    const part = gl.createShader(type)!; // one program
    gl.shaderSource(part, text); gl.compileShader(part); gl.attachShader(program, part); // compile and add
  }
  gl.linkProgram(program); gl.useProgram(program); // ready
  gl.uniform1f(gl.getUniformLocation(program, "frost"), frosted ? 1 : 0); // which glass
  gl.uniform1f(gl.getUniformLocation(program, "see"), clear ? 1 : 0);
  gl.uniform1f(gl.getUniformLocation(program, "bend"), 18); // the island's own numbers
  gl.uniform1f(gl.getUniformLocation(program, "soft"), 3);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); // the corners
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW); // one big triangle
  gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0); // hand them over
  const uniform = (name: string) => gl.getUniformLocation(program, name); // find a value in the program
  const textures = ["pic", "mask", "field"].map((name, i) => { // the three pictures
    const texture = gl.createTexture()!; // a slot on the card
    gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, texture); // use slot i
    for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE); // no repeating
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); // smooth, never pixelated
    gl.uniform1i(uniform(name), i); // tell the program the slot
    return texture;
  });
  const put = (i: number, source: TexImageSource) => { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, textures[i]); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source); }; // upload
  let origin = [0, 0], place = [0, 0], ready = false, busy = false, again = false, filming = false; // desktop corner, window corner, picture there?, taking one?, one more wanted?
  const patch = document.createElement("canvas"); // where a video frame is cut to size
  let last: { paint: (c: CanvasRenderingContext2D) => void; edge: number } | undefined; // the newest shapes, to redraw at a new size
  let bx = 0, by = 0, strong = 0; // the water edge: where it swells and how much
  const draw = () => {
    if (!ready) return; // no picture yet
    gl.viewport(0, 0, canvas.width, canvas.height); // the whole canvas
    gl.uniform2f(uniform("size"), canvas.width, canvas.height); // window size
    gl.uniform2f(uniform("at"), place[0] - origin[0], place[1] - origin[1]); // where to look in the picture
    gl.drawArrays(gl.TRIANGLES, 0, 3); // paint
  };
  return {
    // New shapes (only when the content changes). "edge" = how wide the curved border is (the island's is 24).
    shape(paint: (c: CanvasRenderingContext2D) => void, edge = 24): void {
      last = { paint, edge };
      const { width: w, height: h } = canvas, sharp = new OffscreenCanvas(w, h); // the drawing
      const c = sharp.getContext("2d", { willReadFrequently: true })! as unknown as CanvasRenderingContext2D; // we read it back
      c.scale(devicePixelRatio, devicePixelRatio); c.fillStyle = c.strokeStyle = "#fff"; paint(c); // the shapes, in page units
      put(1, sharp); // the cover
      gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D, textures[2]); // the distance picture
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, field(c.getImageData(0, 0, w, h).data, w, h, devicePixelRatio));
      gl.uniform1f(uniform("edge"), edge); gl.uniform1f(uniform("ratio"), devicePixelRatio); draw(); // show
    },
    // The window has a new size: stretch nothing, draw the shapes again to fit.
    fit(): void {
      canvas.width = innerWidth * devicePixelRatio; canvas.height = innerHeight * devicePixelRatio;
      if (last) this.shape(last.paint, last.edge);
    },
    // The cursor, in screen dots (null = water off): ease the swell toward it. Says whether the water is busy.
    pointer(at: { x: number; y: number } | null): boolean {
      const r = devicePixelRatio, x = at ? at.x - place[0] : 0, y = at ? at.y - place[1] : 0; // inside this window
      const out = at ? Math.hypot(Math.max(10 * r - x, 0, x - canvas.width + 10 * r), Math.max(10 * r - y, 0, y - canvas.height + 10 * r)) : Infinity; // how far outside the card
      const want = Math.max(0, 1 - out / (56 * r)); // full on the card, gone 56 away (as on the island)
      if (strong < 0.01 && want > 0) { bx = x; by = y; } // starts right under the cursor
      const before = [bx, by, strong].join();
      strong += (want - strong) * 0.16; if (strong < 0.003 && want === 0) strong = 0; // follows with a little delay
      if (strong > 0) { bx += (x - bx) * 0.26; by += (y - by) * 0.26; }
      if ([bx, by, strong].join() !== before) { gl.uniform3f(uniform("swell"), bx, by, strong); draw(); } // only when it changed
      return strong > 0;
    },
    // The window moved: slide the picture at once.
    move(x: number, y: number): void { place = [x, y]; draw(); },
    // Use a video frame as the picture: paint the part of the wallpaper behind this window, the same way the wallpaper shows it.
    film(video: HTMLVideoElement, look: Parameters<typeof drawWallpaper>[2]): void {
      const room = 40, left = place[0] - room, top = place[1] - room; // a little more than the window, for the bend at the rim
      patch.width = canvas.width + room * 2; patch.height = canvas.height + room * 2; // setting the size also wipes it
      drawWallpaper(patch, video, look, left, top); // the wallpaper behind us
      put(0, patch); gl.uniform2f(uniform("picSize"), patch.width, patch.height); // upload it
      origin = [left, top]; filming = true; ready = true; draw(); // show
    },
    // Use any drawing as the picture, lined up with the canvas (the flip clock puts a picture of itself behind its glass).
    still(picture: HTMLCanvasElement, bend = 18, soft = 3): void {
      gl.uniform1f(uniform("bend"), bend); gl.uniform1f(uniform("soft"), soft);
      put(0, picture); gl.uniform2f(uniform("picSize"), picture.width, picture.height); // upload it
      origin = [0, 0]; place = [0, 0]; ready = true; draw(); // show
    },
    // Back to desktop pictures.
    unfilm(): void { filming = false; },
    // Take one picture of the desktop (wallpaper and icons, never the apps).
    async shoot(): Promise<void> {
      if (filming) return; // the video is the picture now
      if (busy) { again = true; return; } // one at a time, and once more afterwards
      busy = true;
      do {
      again = false;
      try {
        const bytes = await invoke<ArrayBuffer>(source); // 8 bytes of corner, then a BMP picture
        origin = [...new Int32Array(bytes, 0, 2)]; // the desktop's corner
        const bitmap = await createImageBitmap(new Blob([bytes.slice(8)], { type: "image/bmp" })); // read the picture
        put(0, bitmap); gl.uniform2f(uniform("picSize"), bitmap.width, bitmap.height); bitmap.close(); // upload it
        ready = true; draw(); // show
      } catch (e) { console.warn("desk picture", e); } // keep the old picture
      } while (again); // something changed while we were busy: take a fresh one
      busy = false;
    },
  };
}
