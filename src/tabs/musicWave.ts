// musicWave.ts: the soft white "mountain" wave along the bottom edge of the Music tab (an optional effect, Settings > Music).
// It is drawn on a canvas once per screen frame. The hills drift sideways while a song plays, grow with the sound level, and settle low when paused.

const HEIGHT = 36; // the canvas is this many pixels tall (the tallest hill can reach almost this high)
const STEP = 2; // the outline is measured every 2 pixels, so the curve looks smooth and not like straight pieces
const COLOUR = "#fff"; // the wave is plain white (like the user's screenshot)

// What the tab hands over on every frame.
export interface WaveInput {
  time: number; // the browser's frame time in milliseconds (drives the drifting)
  playing: boolean; // true = the hills move and grow, false = they settle low and calm
  level: number; // how loud the sound is right now, from 0 (silent) to 1 (loud)
}

// Makes the drawing function for one canvas. The returned function is called on every frame.
export function createWave(canvas: HTMLCanvasElement): (input: WaveInput) => void {
  const ctx = canvas.getContext("2d")!; // the pen
  let width = 0; // the width the canvas was last sized for, in CSS pixels
  let scale = 0; // the screen's pixel density the canvas was last sized for
  let last = 0; // the time of the previous frame
  let phase = 0; // how far the hills have drifted (in radians)
  let amp = 0.12; // how tall the hills are right now, 0..1 (eases toward its goal so nothing jumps)

  return ({ time, playing, level }) => {
    const dt = Math.min(50, Math.max(0, time - last)); // milliseconds since the last frame (capped, so a pause in the app does not make a jump)
    last = time; // remember it
    const w = canvas.clientWidth; // how wide the canvas is on screen right now (it changes while the island glides)
    const dpr = window.devicePixelRatio || 1; // screen pixel density (125 percent scaling = 1.25), so the edge stays sharp and soft
    if (w < 2) return; // not laid out yet (tab hidden): nothing to draw
    if (w !== width || dpr !== scale) { // size changed: resize the canvas' real pixel grid
      width = w; // remember
      scale = dpr; // remember
      canvas.width = Math.round(w * dpr); // real pixels across
      canvas.height = Math.round(HEIGHT * dpr); // real pixels high
    }
    const goal = playing ? 0.3 + 0.7 * Math.min(1, Math.max(0, level)) : 0.1; // the height we are heading for: grows with the sound, low when paused
    amp += (goal - amp) * (1 - Math.exp(-dt / (goal > amp ? 90 : 320))); // rise fast, fall slowly (like a level meter)
    phase += dt * (playing ? 0.0016 : 0.0003); // drift speed: slow and steady while playing, almost still when paused

    ctx.setTransform(scale, 0, 0, scale, 0, 0); // from here on we draw in CSS pixels
    ctx.clearRect(0, 0, w, HEIGHT); // wipe the last frame
    ctx.beginPath(); // start the outline
    ctx.moveTo(0, HEIGHT); // bottom left corner
    for (let x = 0; x <= w + STEP; x += STEP) { // walk along the bottom edge
      const px = Math.min(x, w); // never past the right edge
      const u = px / w; // position across, 0 (left) to 1 (right)
      const envelope = Math.pow(Math.sin(Math.PI * u), 1.3); // 0 at both ends and tall in the middle, so the wave never pokes out of the island's rounded corners
      const n = 0.5 * Math.sin(u * 7 + phase) + 0.3 * Math.sin(u * 13 - phase * 1.3 + 1.7) + 0.2 * Math.sin(u * 3 + phase * 0.7 + 0.5); // three slow sine waves added: the hills (between -1 and 1)
      const h = HEIGHT * envelope * (0.1 + 0.9 * amp * Math.pow(Math.min(1, Math.max(0, 0.5 + 0.9 * n)), 1.4)); // the hill height here, always a little above the edge (the sines rarely add up to their full height, so they are stretched by 0.9 and the power 1.4 makes the peaks stand out and the valleys deeper)
      ctx.lineTo(px, HEIGHT - h); // the outline goes up to this height
    }
    ctx.lineTo(w, HEIGHT); // bottom right corner
    ctx.closePath(); // back to the start
    ctx.fillStyle = COLOUR; // white
    ctx.fill(); // fill the mountain
    ctx.lineWidth = 0.8; // a hair-thin extra line
    ctx.strokeStyle = "rgba(255, 255, 255, 0.55)"; // see-through white: it softens the top edge (nothing may look pixelated)
    ctx.stroke(); // draw it
  };
}
