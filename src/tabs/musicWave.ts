// musicWave.ts: the soft "mountain" wave along the bottom edge of the Music tab (an optional effect, Settings > Music).
// It is drawn on a canvas once per screen frame. The hills drift sideways while a song plays, grow with the sound level, and settle low when paused.
// The surface is also WATER (task 42): the mouse makes it rise a little toward the pointer, dip when pressed, and gentle ripples run sideways and fade out.
// In the Glass and Frost themes the island's edge swells toward the cursor (glass.ts); the wave follows that swelling edge, so no glass strip shows under it.
// THE SHOW (2026-12-16, only with a cover palette, Settings > Music > wave and line colours = cover): three layers of hills (back, middle, front) in the two colours of the cover, a gradient that slowly drifts along the wave, a glowing crest line, a PLAYHEAD riding the wave at the song position, and a beat: when the sound jumps up the whole wave flashes, a ripple runs out of the playhead, a ring grows around it and a few sparkles float up. Without a palette (colour = White) the wave is the old single white one.

import { glassSwell, SWELL_PX, SWELL_SPREAD } from "../glass/glass"; // where the glass edge swells right now, and how much
import type { Palette } from "./coverColour"; // the two cover colours
import { bandAt, type Bands } from "../soundBands"; // the pitch ranges of the sound (bass left, treble right)

const HILL = 36; // the tallest hill can reach this many pixels above the bottom edge
const CANVAS_H = 140; // the canvas is taller than the hills: the extra room is for the water, so a peak is never cut flat at the top
const EXTRA = 20; // extra canvas room BELOW the bottom edge, for the swelling glass edge (it swells at most 16 px)
const STEP = 2; // the outline is measured every 2 pixels, so the curve looks smooth and not like straight pieces
const FLOOR = 0.6; // the wave is never thinner than this (pixels) on the flat part, so the line never vanishes in a calm moment
const WHITE = [255, 255, 255]; // the colour without a palette (like the user's first screenshot)
// How the three layers look in each theme. back / mid / front = how solid each layer is (1 = fully solid), milk = how far the front colours move toward white, crest = thickness of the glowing line on top. Black: solid hills. Glass: see-through ribbons with a thicker glowing edge, so the desktop shines through the wave. Frost: soft pastel mist (a bit milky, a bit see-through).
const LOOKS: Record<string, { back: number; mid: number; front: number; milk: number; crest: number }> = {
  default: { back: 0.5, mid: 0.72, front: 1, milk: 0, crest: 1.5 }, // Black: the look the user has now
  glass: { back: 0.12, mid: 0.2, front: 0.32, milk: 0.1, crest: 2.4 }, // Glass: crystal ribbons
  frost: { back: 0.4, mid: 0.6, front: 0.82, milk: 0.32, crest: 1.8 }, // Frost: pastel mist
};

// ---- the water (a row of little springs side by side, each one pulls on its neighbours). Kept SMALL on purpose: the user found it moved too much ----
const SPREAD = 0.5; // how strongly a column drags its neighbours along: the bigger, the faster ripples travel (kept well under 1, so the water can never blow up)
const DAMP = 0.985; // every small step the movement keeps this share of its speed: ripples die out quickly (well under a second)
const SPRING = 0.004; // a weak pull back to the flat level, so the water always settles
const REACH = 45; // the pointer starts to touch the water this many pixels above the surface
const SIGMA = 26; // how wide the bump under the pointer is (pixels, soft bell shape)
const RISE = 5; // pixels the water climbs toward the pointer when it is right above the surface (small)
const DIP = 3; // pixels the water gives way when the pointer is pressed down into it (small)
const PULL = 0.04; // how hard the water is pulled toward its goal under the pointer, per small step (soft, so it flows and does not snap)
const SPLASH = 0.02; // how much a fast sideways mouse movement kicks the water (makes the ripples: very gentle)
const SMOOTH = 0.12; // after every small step each column leans this much toward the average of its neighbours: higher = smoother, softer ripples

// ---- the show ----
const BEAT_RISE = 0.12; // the sound must be this much louder than its own average to count as a beat
const BEAT_MIN = 0.22; // ... and at least this loud
const BEAT_GAP = 220; // at least this many milliseconds between two beats
const KICK = 1.5; // how hard a beat pushes the water down around the playhead (it rebounds and sends ripples out both sides)
const SPARKS = 40; // at most this many sparkles float at the same time

// One sparkle: where it is (across, and how high above the bottom edge), how it moves (pixels per second), how old it is, how long it lives (milliseconds) and how big it is.
interface Spark { x: number; up: number; vx: number; vy: number; age: number; life: number; r: number }

// What the tab hands over on every frame.
export interface WaveInput {
  time: number; // the browser's frame time in milliseconds (drives the drifting)
  playing: boolean; // true = the hills move and grow, false = they settle low and calm
  level: number; // how loud the sound is right now, from 0 (silent) to 1 (loud)
  palette?: Palette | null; // the two cover colours; null or missing = the plain white wave. The wave glides to a new palette, so a new song fades from the old colours.
  bands?: Bands | null; // the pitch ranges: the hills then follow the real frequencies; missing = the drifting hills (the desktop widget)
  progress?: number; // how far the song is, 0 (start) to 1 (end): the playhead rides the wave there. Missing = no playhead.
}

const css = (c: number[], alpha: number): string => `rgba(${Math.round(c[0])},${Math.round(c[1])},${Math.round(c[2])},${alpha})`; // a colour as CSS text
const mix = (c: number[], k: number): number[] => [c[0] + (255 - c[0]) * k, c[1] + (255 - c[1]) * k, c[2] + (255 - c[2]) * k]; // a colour moved k (0..1) of the way toward white
const unit = (v: number): number => Math.min(1, Math.max(0, v)); // keep a number inside 0..1

// Makes the drawing function for one canvas. The returned function is called on every frame.
export function createWave(canvas: HTMLCanvasElement, tall = 1): (input: WaveInput) => void {
  const high = HILL * tall; // the tallest hill of this canvas (the desktop widget asks for taller ones)
  const ctx = canvas.getContext("2d")!; // the pen
  const calm = window.matchMedia("(prefers-reduced-motion: reduce)"); // true when the person wants no motion (then the water ignores the mouse and the show has no beat effects)
  let width = 0; // the width the canvas was last sized for, in CSS pixels
  let scale = 0; // the screen's pixel density the canvas was last sized for
  let last = 0; // the time of the previous frame
  let phase = 0; // how far the front hills have drifted (in radians)
  let phase2 = 0; // how far the back and middle hills have drifted (slower, so the layers slide past each other)
  let amp = 0.12; // how tall the hills are right now, 0..1 (eases toward its goal so nothing jumps)
  const colA = [255, 255, 255]; // the main colour the wave is drawn in right now (glides toward the wanted colour)
  const colB = [255, 255, 255]; // the partner colour (same)
  let rich = 0; // how much of the show is visible: 0 = plain white wave, 1 = everything (glides, so switching fades)
  let avgLevel = 0; // the sound level's own slow average (a beat is a level well above it)
  let lastBeat = -1000; // when the last beat happened
  let flash = 0; // 1 right at a beat, fades to 0: the wave brightens and its glow grows
  let halo = 1; // age of the ring around the playhead, 0 (just born) to 1 (gone)
  const sparks: Spark[] = []; // the floating sparkles
  let water = new Float32Array(0); // how far each column of water is above (+) or below (-) its hill, in pixels
  let speed = new Float32Array(0); // how fast each column of water is moving up (+) or down (-)
  let hill = new Float32Array(0); // the front hill height of each column this frame (needed to know how far the pointer is from the surface)
  let hillM = new Float32Array(0); // the middle layer's hill height of each column
  let hillB = new Float32Array(0); // the back layer's hill height of each column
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
  host?.addEventListener("pointerleave", () => { inside = false; }); // the mouse left: the water lets go and settles

  return ({ time, playing, level, palette, progress, bands }) => {
    const dt = Math.min(50, Math.max(0, time - last)); // milliseconds since the last frame (capped, so a pause in the app does not make a jump)
    last = time; // remember it
    const ease = 1 - Math.exp(-dt / 450); // how far the colours move toward their goal this frame (about half a second to settle)
    const goalA = palette?.a ?? WHITE; // the goal colours (white when there is no palette)
    const goalB = palette?.b ?? WHITE;
    for (let c = 0; c < 3; c++) { colA[c] += (goalA[c] - colA[c]) * ease; colB[c] += (goalB[c] - colB[c]) * ease; } // glide each channel
    rich += ((palette ? 1 : 0) - rich) * ease; // the show fades in or out
    const w = canvas.clientWidth; // how wide the canvas is on screen right now (it changes while the island glides)
    const dpr = window.devicePixelRatio || 1; // screen pixel density (125 percent scaling = 1.25), so the edge stays sharp and soft
    if (w < 2) return; // not laid out yet (tab hidden): nothing to draw
    const notch = document.getElementById("notch"); // the island box: it has the rounded bottom corners the wave must stay inside
    const nr = notch?.getBoundingClientRect(); // where the island is on screen
    const rad = notch && nr ? Math.max(0, Math.min(parseFloat(getComputedStyle(notch).borderBottomLeftRadius) || 0, nr.width / 2, nr.height / 2)) : 0; // the roundness of the bottom corners right now (it glides with the island)
    const cr0 = canvas.getBoundingClientRect(); // where the canvas is on screen
    const a = nr ? nr.left - cr0.left : 0; // the island's left side, in canvas pixels (the canvas reaches 20 px past the island on both sides, so the swollen corners have room)
    const b = nr ? nr.right - cr0.left : w; // its right side
    const inner = (x: number) => Math.min(1, Math.max(0, (x - a - rad) / Math.max(1, b - a - 2 * rad))); // 0 over the whole rounded corner, then 0..1 along the flat part of the bottom edge: the hills grow on the flat part
    if (w !== width || dpr !== scale) { // size changed: resize the canvas' real pixel grid
      width = w; // remember
      scale = dpr; // remember
      canvas.width = Math.round(w * dpr); // real pixels across
      canvas.height = Math.round((CANVAS_H + EXTRA) * dpr); // real pixels high (the room above the bottom edge plus the room below it)
      const n = Math.floor(w / STEP) + 2; // how many columns of water fit across
      if (n !== water.length) { water = new Float32Array(n); speed = new Float32Array(n); hill = new Float32Array(n); hillM = new Float32Array(n); hillB = new Float32Array(n); bell = new Float32Array(n); scratch = new Float32Array(n); } // new, still water (the island just changed width)
    }
    const goal = playing ? 0.42 + 0.58 * Math.min(1, Math.max(0, level)) : 0.1; // the height we are heading for: grows with the sound, low when paused
    amp += (goal - amp) * (1 - Math.exp(-dt / (goal > amp ? 90 : 320))); // rise fast, fall slowly (like a level meter)
    phase += dt * (playing ? 0.0016 : 0.0003); // drift speed: slow and steady while playing, almost still when paused
    phase2 += dt * (playing ? 0.0011 : 0.0002); // the layers behind drift more slowly

    const n = water.length; // number of columns
    for (let i = 0; i < n; i++) { // measure every hill height (without water yet)
      const u = Math.min(i * STEP, w) / w; // position across, 0 (left) to 1 (right)
      const envelope = Math.pow(Math.sin(Math.PI * inner(Math.min(i * STEP, w))), 1.3); // 0 over both rounded corners and tall in the middle, so the wave never pokes out of (or gets sliced by) the island's rounded corners
      const s = 0.5 * Math.sin(u * 7 + phase) + 0.3 * Math.sin(u * 13 - phase * 1.3 + 1.7) + 0.2 * Math.sin(u * 3 + phase * 0.7 + 0.5); // three slow sine waves added: the hills (between -1 and 1)
      hill[i] = high * envelope * (0.1 + 0.9 * amp * Math.pow(unit(0.5 + 0.9 * s), 1.4)); // the hill height here, always a little above the edge (the sines rarely add up to their full height, so they are stretched by 0.9 and the power 1.4 makes the peaks stand out and the valleys deeper)
      const sM = 0.5 * Math.sin(u * 5 - phase2 + 2.1) + 0.3 * Math.sin(u * 11 + phase2 * 1.4) + 0.2 * Math.sin(u * 2.5 - phase2 * 0.6 + 4); // the middle layer: other lengths, other direction, so it slides against the front one
      const sB = 0.5 * Math.sin(u * 3.5 + phase2 * 0.8 + 0.7) + 0.3 * Math.sin(u * 8 - phase2 * 1.1 + 3.1) + 0.2 * Math.sin(u * 1.8 + phase2 * 0.5); // the back layer: long, lazy hills
      hillM[i] = high * 1.12 * envelope * (0.12 + 0.88 * amp * Math.pow(unit(0.5 + 0.9 * sM), 1.4)); // a bit taller than the front
      hillB[i] = high * 1.3 * envelope * (0.14 + 0.86 * amp * Math.pow(unit(0.5 + 0.9 * sB), 1.3)); // the tallest, mostly behind
    }

    if (bands) for (let i = 0; i < n; i++) { // frequencies known: they replace the drifting hills above
      const u = inner(Math.min(i * STEP, w)); // place along the flat part: 0 = bass end, 1 = treble end
      const envelope = Math.pow(Math.sin(Math.PI * u), 0.5); // only the very ends are pulled down, so bass and treble stay visible
      hill[i] = high * envelope * (0.08 + 0.92 * bandAt(bands.now, u)); // front: the sound right now
      hillM[i] = high * 1.12 * envelope * (0.1 + 0.9 * bandAt(bands.mid, u)); // middle: falls a little later
      hillB[i] = high * 1.3 * envelope * (0.12 + 0.88 * bandAt(bands.back, u)); // back: falls the slowest
    }

    // ---- the beat: the sound jumps above its own average ----
    const p = unit(progress ?? 0); // song position 0..1
    const headX = a + rad + p * Math.max(0, b - a - 2 * rad); // where the playhead rides, in canvas pixels (along the flat part of the bottom edge)
    avgLevel += (level - avgLevel) * (1 - Math.exp(-dt / 450)); // the slow average
    flash *= Math.exp(-dt / 260); // the flash fades
    halo = Math.min(1, halo + dt / 700); // the ring grows
    if (rich > 0.3 && playing && !calm.matches && level > BEAT_MIN && level - avgLevel > BEAT_RISE && time - lastBeat > BEAT_GAP) { // a beat
      lastBeat = time; // remember
      flash = 1; // the wave lights up
      halo = 0; // a new ring is born at the playhead
      for (let i = 1; i < n - 1; i++) speed[i] -= KICK * Math.exp(-((i * STEP - headX) ** 2) / (2 * 34 * 34)); // push the water down around the playhead: it rebounds and sends ripples out to both sides
      const col = Math.min(n - 1, Math.max(0, Math.round(headX / STEP))); // the column under the playhead
      for (let k = 0; k < 3; k++) if (sparks.length < SPARKS) sparks.push({ x: headX + (Math.random() - 0.5) * 60, up: hill[col] + water[col], vx: (Math.random() - 0.5) * 16, vy: 20 + Math.random() * 28, age: 0, life: 900 + Math.random() * 700, r: 0.8 + Math.random() * 1.1 }); // three sparkles float up from the crest
    }
    for (let i = sparks.length - 1; i >= 0; i--) { // move the sparkles
      const sp = sparks[i];
      sp.age += dt; // older
      sp.x += (sp.vx * dt) / 1000; // drift sideways
      sp.up += (sp.vy * dt) / 1000; // rise
      sp.vy *= Math.exp(-dt / 1500); // slow down while rising
      if (sp.age > sp.life || sp.up > CANVAS_H - 6) sparks.splice(i, 1); // gone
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
      target = RISE * want - (RISE + DIP) * Math.min(1, Math.max(0, -gap / 10)); // above: the water climbs a little toward the pointer; pressed in: it gives way a little (soft blend between the two)
      for (let i = 0; i < n; i++) bell[i] = Math.exp(-((i * STEP - px) ** 2) / (2 * SIGMA * SIGMA)); // soft bump shape around the pointer
    }
    touch += (want - touch) * (1 - Math.exp(-dt / 60)); // ease the touch so the water is never yanked
    const kick = mouse ? Math.min(2, swipe * SPLASH) * touch : 0; // sideways movement over the water splashes (capped, gentle)
    swipe = 0; // counted, start again
    if (kick > 0.01) for (let i = 0; i < n; i++) speed[i] -= kick * bell[i]; // push the water under the pointer down a little: it rebounds up and sends small ripples out both sides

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
    ctx.clearRect(0, 0, w, CANVAS_H + EXTRA); // wipe the last frame
    if (!notch || !nr) return; // no island box to follow
    // ---- the wave is a band along the island's OWN bottom outline (task 50, user recording: at a swollen corner the white was only a thin tail that ended before the bulge) ----
    // Every point of the outline (along the flat bottom only) is pushed out by the swell (the same bell the black island / the glass uses), so the wave follows the swollen edge, corners included. The INNER edge is the outline pulled in by the thickness: the hills on the flat part, nothing round the corners (user, task 51: it stays flat).
    const y1 = nr.bottom - cr0.top; // the island's bottom edge, in canvas pixels
    const swell = glassSwell(); // where the edge swells right now (window pixels), null = nothing swells
    const pushAt = (x: number): number => { // how far the edge swells out at this outline point (0 when nothing swells)
      if (!swell) return 0; // flat edge
      const dx = cr0.left + x - swell.x; // sideways distance to the swell's middle (window pixels)
      const dy = cr0.top + y1 - swell.y; // vertical distance
      return swell.k * SWELL_PX * Math.exp(-(dx * dx + dy * dy) / (2 * SWELL_SPREAD * SWELL_SPREAD)); // the same bell shape the black island and the glass use
    };
    // The outline points (along the flat bottom only: task 54, user: one wave, no drawn corner pieces): place, how far the edge rides out, and the thickness of the three layers (front, middle, back).
    const pts: { x: number; lift: number; tF: number; tM: number; tB: number }[] = [];
    for (let x = a + rad; x <= b - rad; x += STEP) {
      const col = Math.min(n - 1, Math.max(0, Math.round(x / STEP))); // the water column here
      const fade = Math.pow(Math.sin(Math.PI * inner(x)), 0.5); // 0 at both ends of the flat part, 1 in the middle: the wave rises out of the edge and sinks back into it
      const top = CANVAS_H - 1.5; // never taller than the canvas
      pts.push({
        x,
        lift: pushAt(x) - 0.5, // the whole wave rides out with the swollen edge (0.5 px less when nothing swells, so no fringe shows outside the black); it keeps its OWN thickness, so at both ends it is 0 thick even when the cursor swells the edge there (task 55)
        tF: Math.min(top, Math.max(FLOOR * fade, hill[col] + water[col] * fade)), // front: hills plus water, with a hair-thin floor that also fades to nothing at the ends
        tM: Math.min(top, Math.max(FLOOR * fade, hillM[col] * fade)), // middle layer
        tB: Math.min(top, Math.max(FLOOR * fade, hillB[col] * fade)), // back layer
      });
    }
    const band = (key: "tF" | "tM" | "tB"): void => { // the path of one layer: the inner edge left to right, then the outer edge (the swollen outline) right to left
      ctx.beginPath();
      pts.forEach((q, i) => { const y = y1 + q.lift - q[key]; if (i === 0) ctx.moveTo(q.x, y); else ctx.lineTo(q.x, y); });
      for (let i = pts.length - 1; i >= 0; i--) ctx.lineTo(pts[i].x, y1 + pts[i].lift);
      ctx.closePath();
    };
    const x0 = a + rad, x1 = Math.max(x0 + 1, b - rad); // the flat part, for the gradients
    const midStop = 0.3 + 0.4 * (0.5 + 0.5 * Math.sin(time / 3500)); // the place where the second colour peaks: it drifts slowly along the wave
    const gradient = (c1: number[], c2: number[], alpha: number): CanvasGradient => { // colour 1 at both ends, colour 2 in a drifting middle
      const g = ctx.createLinearGradient(x0, 0, x1, 0);
      g.addColorStop(0, css(c1, alpha)); g.addColorStop(midStop, css(c2, alpha)); g.addColorStop(1, css(c1, alpha));
      return g;
    };
    const look = LOOKS[document.documentElement.dataset.theme ?? ""] ?? LOOKS.default; // the layer look for the theme on screen right now
    const lit = flash * 0.35; // how much the front layer brightens at a beat
    const fa = mix(colA, lit + look.milk), fb = mix(colB, lit + look.milk); // the front colours, flashing toward white at a beat (and a bit milky in Frost)

    const crest = (key: "tF" | "tM" | "tB", col: number[], alpha: number, width: number): void => { // a thin light line along the top of one layer
      ctx.beginPath();
      pts.forEach((q, i) => { const y = y1 + q.lift - q[key] - 0.3; if (i === 0) ctx.moveTo(q.x, y); else ctx.lineTo(q.x, y); });
      ctx.lineWidth = width; ctx.lineJoin = "round"; ctx.lineCap = "round"; ctx.strokeStyle = css(mix(col, 0.5), alpha * rich); ctx.stroke();
    };
    if (rich > 0.01) { // the layers behind (only in the show): each has its own colour, its own crest line, so they read as three hills
      band("tB"); ctx.fillStyle = gradient(colB, mix(colB, 0.25), look.back * rich); ctx.fill(); crest("tB", colB, 0.55, 1); // back: long lazy hills in the partner colour
      band("tM"); ctx.fillStyle = gradient(mix(colA, 0.15), colB, look.mid * rich); ctx.fill(); crest("tM", colA, 0.7, 1.2); // middle: slides against the front one
    }
    band("tF"); ctx.fillStyle = gradient(fa, fb, look.front); ctx.fill(); // front: the main wave (plain white when the palette is none; see-through in Glass)

    if (rich > 0.02 && pts.length > 1) { // the glowing crest line along the top of the front layer
      ctx.beginPath();
      pts.forEach((q, i) => { const y = y1 + q.lift - q.tF - 0.3; if (i === 0) ctx.moveTo(q.x, y); else ctx.lineTo(q.x, y); });
      ctx.lineWidth = look.crest; ctx.lineJoin = "round"; ctx.lineCap = "round"; // the line is thicker in Glass, where it is the wave's main edge
      ctx.strokeStyle = css(mix(colA, 0.65), 0.9 * rich); // a light tint of the main colour
      ctx.shadowColor = css(colA, 0.9 * rich); ctx.shadowBlur = 6 + 14 * flash; // the glow grows at a beat
      ctx.stroke();
      ctx.shadowBlur = 0; // glow off again
    }

    if (rich > 0.02) { // the sparkles
      sparks.forEach((sp, i) => {
        const k = 1 - sp.age / sp.life; // 1 when born, 0 when gone
        ctx.globalAlpha = rich * 0.85 * k * Math.min(1, sp.age / 120); // fade in fast, fade out slowly
        ctx.fillStyle = css(mix(i % 2 ? colB : colA, 0.45), 1); // alternate the two colours, a little lighter
        ctx.beginPath(); ctx.arc(sp.x, y1 - sp.up, sp.r, 0, Math.PI * 2); ctx.fill();
      });
      ctx.globalAlpha = 1; // back to normal
    }

    if (rich > 0.02 && progress !== undefined && pts.length > 1 && playing) { // a faint beam of light rising from the playhead toward the time line (it pulses at a beat)
      const at0 = pts[Math.min(pts.length - 1, Math.max(0, Math.round((headX - x0) / STEP)))];
      const cy0 = y1 + at0.lift - at0.tF; // the crest under the playhead
      const top = Math.max(2, cy0 - 56); // the beam fades out about 56 px up (the canvas ends there)
      const beam = ctx.createLinearGradient(0, cy0, 0, top);
      beam.addColorStop(0, css(mix(colA, 0.4), (0.4 + 0.4 * flash) * rich)); beam.addColorStop(1, css(colA, 0));
      ctx.fillStyle = beam; ctx.fillRect(headX - 1, top, 2, cy0 - top);
    }

    if (rich > 0.02 && progress !== undefined && pts.length > 1) { // the playhead: a glowing dot on the crest at the song position, with a soft light and the beat ring
      const at = pts[Math.min(pts.length - 1, Math.max(0, Math.round((headX - x0) / STEP)))]; // the outline point under the playhead
      const cy = y1 + at.lift - at.tF; // the crest there
      const glow = ctx.createRadialGradient(headX, cy, 0, headX, cy, 16 + 8 * flash); // a soft light round the dot
      glow.addColorStop(0, css(colA, 0.55 * rich)); glow.addColorStop(1, css(colA, 0));
      ctx.fillStyle = glow; ctx.beginPath(); ctx.arc(headX, cy, 16 + 8 * flash, 0, Math.PI * 2); ctx.fill();
      if (halo < 1) { // the ring that grows at a beat
        ctx.beginPath(); ctx.arc(headX, cy, 3 + halo * 24, 0, Math.PI * 2);
        ctx.lineWidth = 1.5; ctx.strokeStyle = css(mix(colA, 0.5), (1 - halo) * 0.6 * rich); ctx.stroke();
      }
      ctx.shadowColor = css(colA, rich); ctx.shadowBlur = 10; // the dot itself glows
      ctx.fillStyle = css(mix(colA, 0.8), rich);
      ctx.beginPath(); ctx.arc(headX, cy, 2.8, 0, Math.PI * 2); ctx.fill();
      ctx.shadowBlur = 0; // glow off again
    }
  };
}
