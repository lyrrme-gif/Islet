// glass.ts: LIQUID GLASS. It bends and frosts a still picture of the desktop inside any white shape ("the mask").
import { invoke } from "@tauri-apps/api/core"; // Rust commands

const VERTEX = "attribute vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }"; // one triangle over the whole window
// The colour of every dot of the window.
const PIXEL = `precision mediump float;
uniform sampler2D pic, mask, soft; uniform vec2 size, at, picSize; // pictures, window size, window place, picture size
void main(){
  vec2 px = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y), uv = px / size; // this dot, counted from the top
  float shape = texture2D(mask, uv).a; // 1 inside the glass
  float h = texture2D(soft, uv).a; // the blurred shape: how deep inside we are
  vec2 e = 4.0 / size; // step for the slope
  vec2 g = vec2(texture2D(soft, uv + vec2(e.x, 0.0)).a - texture2D(soft, uv - vec2(e.x, 0.0)).a, texture2D(soft, uv + vec2(0.0, e.y)).a - texture2D(soft, uv - vec2(0.0, e.y)).a); // slope, points inward
  vec2 from = at + px + g * 46.0; // the rim bends the picture like a lens
  vec3 c = vec3(0.0); // frost: average of a small cloud of dots
  for (int i = 0; i < 16; i++) { float a = float(i) * 2.4, r = sqrt(float(i) + 0.5) * 2.2; c += texture2D(pic, (from + vec2(cos(a), sin(a)) * r) / picSize).rgb; }
  c = mix(c / 16.0 * 1.12, vec3(1.0), 0.16); // a little brighter and milky
  float edge = clamp((1.0 - h) * 2.0, 0.0, 1.0); // 1 at the border
  vec2 n = g / max(length(g), 0.0001); // which way the border faces
  float light = pow(abs(dot(n, normalize(vec2(0.6, 0.8)))), 2.0); // lit top-left and bottom-right
  c += edge * edge * (0.18 + 0.7 * light); // the bright rim
  float shade = h * 0.22 * (1.0 - shape); // soft shadow around the glass
  gl_FragColor = vec4(c * shape, shape + shade); // colour already multiplied by its cover
}`;

// Make the glass on one canvas. "shape" draws the white shapes, "move" says where the window is, "shoot" takes a new picture.
export function makeGlass(canvas: HTMLCanvasElement) {
  const gl = canvas.getContext("webgl", { premultipliedAlpha: true, preserveDrawingBuffer: true })!; // the graphics card
  const program = gl.createProgram()!; // the two small programs together
  for (const [type, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, PIXEL]] as const) { // build both
    const part = gl.createShader(type)!; // one program
    gl.shaderSource(part, text); gl.compileShader(part); gl.attachShader(program, part); // compile and add
  }
  gl.linkProgram(program); gl.useProgram(program); // ready
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); // the corners
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW); // one big triangle
  gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0); // hand them over
  const uniform = (name: string) => gl.getUniformLocation(program, name); // find a value in the program
  const textures = ["pic", "mask", "soft"].map((name, i) => { // the three pictures
    const texture = gl.createTexture()!; // a slot on the card
    gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, texture); // use slot i
    for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE); // no repeating
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); // smooth, never pixelated
    gl.uniform1i(uniform(name), i); // tell the program the slot
    return texture;
  });
  const put = (i: number, source: TexImageSource) => { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, textures[i]); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source); }; // upload
  let origin = [0, 0], place = [0, 0], ready = false, busy = false; // desktop corner, window corner, picture there?, taking one?
  const draw = () => {
    if (!ready) return; // no picture yet
    gl.viewport(0, 0, canvas.width, canvas.height); // the whole canvas
    gl.uniform2f(uniform("size"), canvas.width, canvas.height); // window size
    gl.uniform2f(uniform("at"), place[0] - origin[0], place[1] - origin[1]); // where to look in the picture
    gl.drawArrays(gl.TRIANGLES, 0, 3); // paint
  };
  return {
    // New shapes (only when the content changes).
    shape(paint: (c: CanvasRenderingContext2D) => void): void {
      const sharp = new OffscreenCanvas(canvas.width, canvas.height), soft = new OffscreenCanvas(canvas.width, canvas.height); // two drawings
      const c = sharp.getContext("2d")! as unknown as CanvasRenderingContext2D; // draw on the first
      c.scale(devicePixelRatio, devicePixelRatio); c.fillStyle = c.strokeStyle = "#fff"; paint(c); // the shapes, in page units
      const s = soft.getContext("2d")!; s.filter = `blur(${7 * devicePixelRatio}px)`; s.drawImage(sharp, 0, 0); // the blurred copy
      put(1, sharp); put(2, soft); draw(); // show
    },
    // The window moved: slide the same picture, no new one.
    move(x: number, y: number): void { place = [x, y]; draw(); },
    // Take one picture of the desktop (wallpaper and icons, never the apps).
    async shoot(): Promise<void> {
      if (busy) return; // one at a time
      busy = true;
      try {
        const bytes = await invoke<ArrayBuffer>("desk_picture"); // 8 bytes of corner, then a BMP picture
        origin = [...new Int32Array(bytes, 0, 2)]; // the desktop's corner
        const bitmap = await createImageBitmap(new Blob([bytes.slice(8)], { type: "image/bmp" })); // read the picture
        put(0, bitmap); gl.uniform2f(uniform("picSize"), bitmap.width, bitmap.height); bitmap.close(); // upload it
        ready = true; draw(); // show
      } catch (e) { console.warn("desk picture", e); } // keep the old picture
      busy = false;
    },
  };
}
