// musicWave.ts: the soft white "mountain" wave along the bottom edge of the Music tab (an optional effect, Settings > Music).
// It is drawn on a canvas once per screen frame. The hills drift sideways while a song plays, grow with the sound level, and settle low when paused.
// Since task 42 the surface is also WATER: the mouse makes it rise toward the pointer, dip when pressed into it, and ripples run sideways and fade out.

const HILL = 36; // the tallest hill can reach this many pixels above the bottom edge
const CANVAS_H = 64; // the canvas is taller than the hills: the extra room is for the water to splash up, so a peak is never cut flat at the top
const STEP = 2; // the outline is measured every 2 pixels, so the curve looks smooth and not like straight pieces
const COLOUR = "#fff"; // the wave is plain white (like the user's screenshot)

// ---- the water (a row of little springs side by side, each one pulls on its neighbours) ----
const SPREAD = 0.5; // how strongly a column drags its neighbours along: the bigger, the faster ripples travel (kept well under 1, so the water can never blow up)
const DAMP = 0.992; // every small step the movement keeps this share of its speed: ripples fade out in about a second and a half
const SPRING = 0.0025; // a weak pull back to the flat level, so the water always settles
const REACH = 70; // the pointer starts to touch the water this many pixels above the surface
const SIGMA = 22; // how wide the bump under the pointer is (pixels, soft bell shape)
const RISE = 16; // pixels the water climbs toward the pointer when it is right above the surface
const DIP = 10; // pixels the water gives way when the pointer is pressed down into it
const PULL = 0.06; // how hard the water is pulled toward its goal under the pointer, per small step (soft, so it flows and does not snap)
const SPLASH = 0.08; // how much a fast sideways mouse movement kicks the water (makes the ripples)
const SMOOTH = 0.12; // after every small step each column leans this much toward the average of its neighbours: higher = smoother, softer ripples

// What the tab hands over on every frame.
export interface WaveInput {
  time: number; // the browser's frame time in milliseconds (drives the drifting)
  playing: boolean; // true = the hills move and grow, false = they settle low and calm
  level: number; // how loud the sound is right now, from 0 (silent) to 1 (loud)
}

// Makes the drawing function for one canvas. The returned function is called on every frame.
export function createWave(canvas: HTMLCanvasElement): (input: WaveInput) => void {
  const ctx = canvas.getContext("2d")!; // the pen
  const calm = window.matchMedia("(prefers-reduced-motion: reduce)"); // true when the person wants no motion (then the water ignores the mouse)
  let width = 0; // the width the canvas was last sized for, in CSS pixels
  let scale = 0; // the screen's pixel density the canvas was last sized for
  let last = 0; // the time of the previous frame
  let phase = 0; // how far the hills have drifted (in radians)
  let amp = 0.12; // how tall the hills are right now, 0..1 (eases toward its goal so nothing jumps)
  let water = new Float32Array(0); // how far each column of water is above (+) or below (-) its hill, in pixels
  let speed = new Float32Array(0); // how fast each column of water is moving up (+) or down (-)
  let hill = new Float32Array(0); // the hill height of each column this frame (needed to know how far the pointer is from the surface)
  let bell = new Float32Array(0); // how strongly the pointer's bump reaches each column this frame, 0..1
  let scratch = new Float32Array(0); // a spare row used while smoothing the water
  let px = 0; // pointer position across the canvas, in CSS pixels
  let py = 0; // pointer position down the canvas, in CSS pixels (0 = top of the canvas)
  let inside = false; // is the pointer over the tab
  let swipe = 0; // how many pixels the pointer moved sideways since the last frame
  let touch = 0; // how much the pointer touches the water right now, 0..1 (eases, so it never jumps)

  const host = canvas.parentElement; // the whole tab: the canvas itself ignores the mouse, so we listen on the tab
  host?.addEventListener("pointermove", (e: PointerEvent) => { // the mouse moved over the tab
    const r = canvas.getBoundingClientRect(); // where the canvas is on screen
    const nx = e.clientX - r.left; // pointer position inside the canvas, across
    if (inside) swipe += Math.abs(nx - px); // count the sideways movement (it kicks up ripples)
    px = nx; // remember
    py = e.clientY - r.top; // and the vertical position
    inside = true; // the pointer is here
  }, { passive: true });
  host?.addEventListener("pointerleave", () => { inside = false; }); // the mouse left: the water lets go and settles with a few ripples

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
      canvas.height = Math.round(CANVAS_H * dpr); // real pixels high
      const n = Math.floor(w / STEP) + 2; // how many columns of water fit across
      if (n !== water.length) { water = new Float32Array(n); speed = new Float32Array(n); hill = new Float32Array(n); bell = new Float32Array(n); scratch = new Float32Array(n); } // new, still water (the island just changed width)
    }
    const goal = playing ? 0.3 + 0.7 * Math.min(1, Math.max(0, level)) : 0.1; // the height we are heading for: grows with the sound, low when paused
    amp += (goal - amp) * (1 - Math.exp(-dt / (goal > amp ? 90 : 320))); // rise fast, fall slowly (like a level meter)
    phase += dt * (playing ? 0.0016 : 0.0003); // drift speed: slow and steady while playing, almost still when paused

    const n = water.length; // number of columns
    for (let i = 0; i < n; i++) { // measure every hill height (without water yet)
      const u = Math.min(i * STEP, w) / w; // position across, 0 (left) to 1 (right)
      const envelope = Math.pow(Math.sin(Math.PI * u), 1.3); // 0 at both ends and tall in the middle, so the wave never pokes out of the island's rounded corners
      const s = 0.5 * Math.sin(u * 7 + phase) + 0.3 * Math.sin(u * 13 - phase * 1.3 + 1.7) + 0.2 * Math.sin(u * 3 + phase * 0.7 + 0.5); // three slow sine waves added: the hills (between -1 and 1)
      hill[i] = HILL * envelope * (0.1 + 0.9 * amp * Math.pow(Math.min(1, Math.max(0, 0.5 + 0.9 * s)), 1.4)); // the hill height here, always a little above the edge (the sines rarely add up to their full height, so they are stretched by 0.9 and the power 1.4 makes the peaks stand out and the valleys deeper)
    }

    // ---- what the pointer does to the water ----
    const mouse = inside && !calm.matches; // the water reacts only while the pointer is over the tab and motion is wanted
    let target = 0; // the height the water under the pointer is pulled toward
    let want = 0; // how much the pointer touches the water right now (1 = on it, 0 = too far away)
    if (mouse) { // work out how close the pointer is to the surface
      const column = Math.min(n - 1, Math.max(0, Math.round(px / STEP))); // the column under the pointer
      const surface = hill[column] + water[column]; // height of the water there, measured from the bottom edge
      const gap = (CANVAS_H - py) - surface; // pixels the pointer is ABOVE the surface (negative = pressed into it)
      want = gap <= 0 ? 1 : Math.max(0, 1 - gap / REACH); // 1 on the surface, fading to 0 at the reach
      target = RISE * want - (RISE + DIP) * Math.min(1, Math.max(0, -gap / 10)); // above: the water climbs toward the pointer; pressed in: it gives way (soft blend between the two)
      for (let i = 0; i < n; i++) bell[i] = Math.exp(-((i * STEP - px) ** 2) / (2 * SIGMA * SIGMA)); // soft bump shape around the pointer
    }
    touch += (want - touch) * (1 - Math.exp(-dt / 60)); // ease the touch so the water is never yanked
    const kick = mouse ? Math.min(4, swipe * SPLASH) * touch : 0; // sideways movement over the water splashes
    swipe = 0; // counted, start again
    if (kick > 0.01) for (let i = 0; i < n; i++) speed[i] -= kick * bell[i]; // push the water under the pointer down a little: it rebounds up and sends ripples out both sides

    // ---- move the water: a few small steps per frame, so it behaves the same on a 60 and a 144 Hz screen ----
    const steps = Math.min(8, Math.max(1, Math.round((dt / 16.7) * 3))); // small steps this frame (about 3 at 60 fps)
    for (let s = 0; s < steps; s++) { // each small step
      for (let i = 1; i < n - 1; i++) { // every column except the two ends (they stay fixed at zero)
        let force = SPREAD * (water[i - 1] + water[i + 1] - 2 * water[i]) - SPRING * water[i]; // neighbours pull it toward their average, and a weak spring pulls it flat
        if (touch > 0.01) force += PULL * touch * bell[i] * (target - water[i]); // under the pointer the water is pulled toward the goal height
        speed[i] = (speed[i] + force) * DAMP; // speed up by the force, then lose a little speed (the fading)
      }
      for (let i = 1; i < n - 1; i++) water[i] += speed[i]; // then every column moves by its speed
      for (let i = 1; i < n - 1; i++) scratch[i] = water[i] + SMOOTH * (water[i - 1] + water[i + 1] - 2 * water[i]); // every column leans a little toward the average of its two neighbours (into a copy, so the order does not matter): this melts tiny jagged ripples away and keeps the surface soft
      for (let i = 1; i < n - 1; i++) water[i] = scratch[i]; // take the smoothed heights back
    }

    ctx.setTransform(scale, 0, 0, scale, 0, 0); // from here on we draw in CSS pixels
    ctx.clearRect(0, 0, w, CANVAS_H); // wipe the last frame
    ctx.beginPath(); // start the outline
    ctx.moveTo(0, CANVAS_H); // bottom left corner
    for (let i = 0; i < n; i++) { // walk along the bottom edge
      const x = Math.min(i * STEP, w); // never past the right edge
      const taper = Math.pow(Math.sin(Math.PI * (x / w)), 0.5); // the water fades to nothing at both ends, so splashes never poke out of the island's rounded corners
      const h = Math.min(CANVAS_H - 1.5, Math.max(0.6, hill[i] + water[i] * taper)); // hill plus water, kept inside the canvas (the room above the hills is why a high splash is not cut flat)
      ctx.lineTo(x, CANVAS_H - h); // the outline goes up to this height
    }
    ctx.lineTo(w, CANVAS_H); // bottom right corner
    ctx.closePath(); // back to the start
    ctx.fillStyle = COLOUR; // white
    ctx.fill(); // fill the mountain
    ctx.lineWidth = 0.8; // a hair-thin extra line
    ctx.strokeStyle = "rgba(255, 255, 255, 0.55)"; // see-through white: it softens the top edge (nothing may look pixelated)
    ctx.stroke(); // draw it
  };
}
