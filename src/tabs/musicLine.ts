// musicLine.ts: draws the time line of the Music tab on a canvas, once per screen frame (60 times a second), so it flows smoothly.
// The old line was a CSS picture whose width was refreshed only 5 times a second, so it stepped and the wave never moved.

// With a cover palette (Settings > Music > wave and line colours = cover) the played part is a gradient of the two cover colours that slowly drifts, it glows, and the wavy look also reacts to the sound. Without a palette everything is the plain white line.
import type { Palette } from "./coverColour"; // the two cover colours

const ON = "#fff"; // colour of the played part without a palette
const OFF = "rgba(255, 255, 255, 0.2)"; // colour of the part still to come
const WHITE = [255, 255, 255]; // the colour without a palette

// What the tab hands over on every frame.
export interface LineInput {
  palette?: Palette | null; // the two cover colours; null or missing = the plain white line (it glides to a new palette)
  level?: number; // how loud the sound is right now, 0..1 (the wavy look grows with it)
  progress: number; // how far the song is, from 0 (start) to 1 (end)
  playing: boolean; // true = animate, false = settle down quietly
  style: string; // which look: bar, dot, wavy, pixels, song, dots, ticks, pulse
  seed: string; // the song name: gives every song its own "song shape"
  time: number; // the browser's frame time in milliseconds (drives all the movement)
}

type Ctx = CanvasRenderingContext2D; // short name

const BLEED = 12; // the canvas reaches this far past the line box on every side (the same number as in music.css), so the glow is not cut into a hard line

// Everything a look needs to know about the line's place on the canvas.
interface Geo {
  x0: number; // left end of the line
  x1: number; // right end of the line
  px: number; // where the song is right now (between x0 and x1)
  cy: number; // vertical middle
  w: number; // canvas width
  h: number; // canvas height
  amp: number; // how lively it is: 1 while playing, eases to 0 when paused
  t: number; // frame time in milliseconds
  p: number; // progress 0..1
  seed: number; // number made from the song name
  on: string | CanvasGradient; // the paint of the played part (white, or the drifting gradient of the two cover colours)
  level: number; // sound level 0..1, eased
  show: number; // how much of the colour show is visible, 0 (plain white) to 1 (full)
  a: number[]; // main cover colour right now
  b: number[]; // partner cover colour right now
}

const smooth = (v: number) => { const c = Math.min(1, Math.max(0, v)); return c * c * (3 - 2 * c); }; // soft 0..1 ramp (no hard corner)

function hash(text: string): number { // turns a song name into one number, the same name always gives the same number
  let n = 2166136261; // start value
  for (let i = 0; i < text.length; i++) n = Math.imul(n ^ text.charCodeAt(i), 16777619); // mix in every letter
  return n >>> 0; // keep it positive
}

function rand(seed: number, i: number): number { // a repeatable "random" number from 0 to 1 for bar number i of this song
  let t = (seed + Math.imul(i + 1, 0x6d2b79f5)) | 0; // mix seed and position
  t = Math.imul(t ^ (t >>> 15), t | 1); // scramble
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61); // scramble more
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296; // squeeze into 0..1
}

function stroke(c: Ctx, x0: number, x1: number, y: number, width: number, colour: string | CanvasGradient): void { // one straight line with round ends
  c.beginPath(); // new path
  c.moveTo(x0, y); // start
  c.lineTo(x1, y); // end
  c.lineWidth = width; // thickness
  c.lineCap = "round"; // soft ends, never square
  c.strokeStyle = colour; // colour
  c.stroke(); // draw it
}

function pill(c: Ctx, x: number, y: number, w: number, h: number, r: number, colour: string | CanvasGradient): void { // a filled rounded box
  c.beginPath(); // new path
  c.roundRect(x, y, w, h, r); // box with round corners
  c.fillStyle = colour; // colour
  c.fill(); // draw it
}

function circle(c: Ctx, x: number, y: number, r: number, colour: string | CanvasGradient): void { // a filled circle
  c.beginPath(); // new path
  c.arc(x, y, r, 0, Math.PI * 2); // full circle
  c.fillStyle = colour; // colour
  c.fill(); // draw it
}

function track(c: Ctx, g: Geo, width: number): void { // the empty part of a smooth line: from the song position to the end
  stroke(c, g.px, g.x1, g.cy, width, OFF); // dim line
}

// ---------- the looks ----------

function bar(c: Ctx, g: Geo, knob: boolean): void { // plain rounded bar, optionally with a round knob
  stroke(c, g.x0, g.x1, g.cy, 4, OFF); // whole track
  stroke(c, g.x0, g.px, g.cy, 4, g.on); // played part on top
  if (knob) circle(c, g.px, g.cy, 5.5, g.on); // the knob
}

function wavy(c: Ctx, g: Geo): void { // a sine wave that flows to the right, calms down at both ends, ends in a pill (like NotchPixel). With the colour show it grows with the sound, has a thin second wave behind it and a glowing thumb
  track(c, g, 3); // straight dim line after the song position
  const k = (Math.PI * 2) / 17; // wave length is 17 px
  const phase = (g.t / 1000) * 6.5; // the wave slides along with time
  const lively = 1 + g.show * g.level * 1.1; // louder sound = taller wave (only in the colour show)
  const trace = (shift: number, size: number, speed: number): void => { // one wave path from the start to the song position
    c.beginPath(); // the wave is one long path
    for (let x = g.x0; x <= g.px; x += 1) { // every pixel from the start to the song position
      const env = smooth((x - g.x0) / 10) * smooth((g.px - x) / 16); // wave is flat at the start and flat at the thumb
      const y = g.cy + Math.sin(x * k * shift - phase * speed) * size * g.amp * env; // up and down
      if (x === g.x0) c.moveTo(x, y); else c.lineTo(x, y); // start the path, then continue it
    }
  };
  if (g.show > 0.02) { // the thin second wave behind: other length and speed, in the partner colour
    trace(0.62, 3.2 * lively, -0.7);
    c.lineWidth = 1.4; c.lineCap = "round"; c.lineJoin = "round";
    c.strokeStyle = `rgba(${Math.round(g.b[0])},${Math.round(g.b[1])},${Math.round(g.b[2])},${0.55 * g.show})`;
    c.stroke();
  }
  trace(1, 3.4 * lively, 1); // the main wave
  c.lineWidth = 3; // thickness
  c.lineCap = "round"; // soft ends
  c.lineJoin = "round"; // soft bends
  c.strokeStyle = g.on; // colour
  if (g.show > 0.02) { c.shadowColor = `rgba(${Math.round(g.a[0])},${Math.round(g.a[1])},${Math.round(g.a[2])},${0.9 * g.show})`; c.shadowBlur = 5 + 9 * g.level * g.amp; } // the line glows, more when loud
  c.stroke(); // draw the wave
  if (g.show > 0.02) { c.shadowColor = `rgba(${Math.round(g.b[0])},${Math.round(g.b[1])},${Math.round(g.b[2])},${g.show})`; c.shadowBlur = 8 + 8 * g.level * g.amp; } // the thumb glows in the partner colour
  pill(c, g.px - 2, g.cy - 8 - 2 * g.show * g.level * g.amp, 4, 16 + 4 * g.show * g.level * g.amp, 2, g.show > 0.02 ? "#fff" : g.on); // the thumb (white-hot in the show, and it stretches with the sound)
  c.shadowBlur = 0; // glow off again
}

function pixels(c: Ctx, g: Geo): void { // a row of little squares that fill up, the newest one blinks and the squares behind it hop in steps
  const size = 5, gap = 2, step = size + gap; // square size, space, distance between two
  const n = Math.max(1, Math.floor((g.x1 - g.x0 + gap) / step)); // how many squares fit
  const filled = g.p * n; // how many are filled (with a fraction)
  const head = Math.min(n - 1, Math.floor(filled)); // the square being filled now
  for (let k = 0; k < n; k++) { // every square
    const x = g.x0 + k * step; // its left side
    const behind = head - k; // how far it is behind the head (negative = ahead)
    let y = g.cy - size / 2; // its top
    if (behind > 0 && behind < 6) y -= Math.round(Math.sin(g.t / 200 - k * 0.8) * 1.5 * g.amp * (1 - behind / 6)); // a few squares hop up and down in whole steps (pixel feel)
    c.globalAlpha = k === head ? 0.55 + 0.45 * (g.amp ? Math.abs(Math.sin(g.t / 260)) : 1) : 1; // the head blinks while playing
    pill(c, x, y, size, size, 1.2, k <= head ? g.on : OFF); // draw the square (tiny round corners = soft edge)
  }
  c.globalAlpha = 1; // back to normal
}

function song(c: Ctx, g: Geo): void { // bars like the shape of a sound wave, different for every song, bars at the song position bounce
  const bw = 3, gap = 2, step = bw + gap; // bar width, space, distance between two
  const n = Math.max(1, Math.floor((g.x1 - g.x0 + gap) / step)); // how many bars fit
  const played = g.p * n; // how many bars are played (with a fraction)
  const phaseA = rand(g.seed, 9001) * 6.28, phaseB = rand(g.seed, 9002) * 6.28; // two song-specific slow curves
  for (let k = 0; k < n; k++) { // every bar
    const slow = 0.5 + 0.5 * Math.sin(k * 0.16 + phaseA) * Math.sin(k * 0.05 + phaseB); // slow swells, like verses and choruses
    const level = Math.min(1, 0.18 + 0.82 * (0.55 * rand(g.seed, k) + 0.45 * slow)); // bar height 0..1
    let height = level * (g.h - 2); // in pixels
    const near = Math.abs(k - played); // distance to the song position, in bars
    if (near < 6) height *= 1 + 0.3 * g.amp * (1 - near / 6) * Math.sin(g.t / 110 + k * 1.3); // bars close to the position bounce
    height = Math.min(g.h - 1, Math.max(3, height)); // never taller than the canvas, never thinner than a dot
    pill(c, g.x0 + k * step, g.cy - height / 2, bw, height, 1.5, k < played ? g.on : OFF); // draw the bar
  }
}

function dots(c: Ctx, g: Geo): void { // a row of small dots, the song position is a bigger breathing dot
  const step = 8; // distance between dots
  const n = Math.max(1, Math.floor((g.x1 - g.x0) / step) + 1); // how many fit
  const head = Math.min(n - 1, Math.round(g.p * (n - 1))); // the dot at the song position
  for (let k = 0; k < n; k++) { // every dot
    const x = g.x0 + k * step; // its place
    if (k === head) circle(c, x, g.cy, 3.6 + 0.8 * g.amp * Math.sin(g.t / 300), g.on); // the big dot breathes
    else circle(c, x, g.cy, 1.8, k < head ? g.on : OFF); // small dot
  }
}

function ticks(c: Ctx, g: Geo): void { // thin ruler marks, every fifth one taller, the position is a tall mark
  const step = 5; // distance between marks
  const n = Math.max(1, Math.floor((g.x1 - g.x0) / step) + 1); // how many fit
  const head = Math.min(n - 1, Math.round(g.p * (n - 1))); // the mark at the song position
  for (let k = 0; k < n; k++) { // every mark
    const tall = k % 5 === 0; // every fifth is taller
    const height = k === head ? g.h - 2 : tall ? 13 : 8; // the position mark is the tallest
    pill(c, g.x0 + k * step - 1, g.cy - height / 2, 2, height, 1, k <= head ? g.on : OFF); // draw the mark
  }
}

function pulse(c: Ctx, g: Geo): void { // a heartbeat line (like a heart monitor) that scrolls along the played part
  const shape: [number, number][] = [[0, 0], [0.28, 0], [0.34, -0.18], [0.42, 0], [0.48, 1], [0.56, -0.7], [0.62, 0], [0.72, -0.25], [0.8, 0], [1, 0]]; // one heartbeat, from 0 to 1 along its length (height from -1 to 1)
  const beat = (u: number): number => { // height of the heartbeat at place u
    for (let i = 1; i < shape.length; i++) { // find the two points u lies between
      if (u <= shape[i][0]) { const [ua, va] = shape[i - 1], [ub, vb] = shape[i]; return va + ((u - ua) / (ub - ua)) * (vb - va); } // straight piece between them
    }
    return 0; // after the last point: flat
  };
  track(c, g, 3); // straight dim line after the position
  c.beginPath(); // the heartbeat is one long path
  const length = 46; // one heartbeat is 46 px long
  for (let x = g.x0; x <= g.px; x += 1) { // every pixel up to the song position
    const u = ((((x - g.t * 0.05) % length) + length) % length) / length; // place inside the heartbeat, moving to the right with time
    const env = smooth((x - g.x0) / 10) * smooth((g.px - x) / 14); // calm at both ends
    const y = g.cy - beat(u) * (g.h * 0.42) * g.amp * env; // up and down
    if (x === g.x0) c.moveTo(x, y); else c.lineTo(x, y); // build the path
  }
  c.lineWidth = 2.4; // thickness
  c.lineCap = "round"; // soft ends
  c.lineJoin = "round"; // soft bends
  c.strokeStyle = g.on; // colour
  c.stroke(); // draw it
  circle(c, g.px, g.cy, 3.6, g.on); // a small round head
}

// Make a drawing function for one canvas. Call the returned function on every frame.
export function createLine(canvas: HTMLCanvasElement): (input: LineInput) => void {
  const c = canvas.getContext("2d")!; // the drawing tool
  let amp = 0; // how lively (eases between 0 and 1)
  let last = 0; // time of the previous frame
  let show = 0; // how much of the colour show is visible (glides, so switching fades)
  let level = 0; // sound level, eased so the line never twitches
  const colA = [255, 255, 255]; // main colour right now (glides toward the wanted one)
  const colB = [255, 255, 255]; // partner colour right now
  return (input: LineInput): void => { // the per-frame drawing
    const dpr = window.devicePixelRatio || 1; // screen scaling (125 percent etc.): drawing sharp at any scaling
    const w = canvas.clientWidth, h = canvas.clientHeight; // size on screen, in CSS pixels (with the bleed)
    const boxH = h - 2 * BLEED; // height of the line box itself
    if (w - 2 * BLEED < 8 || boxH < 4) return; // not laid out yet: nothing to draw
    const bw = Math.round(w * dpr), bh = Math.round(h * dpr); // size of the real picture
    if (canvas.width !== bw || canvas.height !== bh) { canvas.width = bw; canvas.height = bh; } // resize it only when needed
    c.setTransform(1, 0, 0, 1, 0, 0); c.clearRect(0, 0, canvas.width, canvas.height); // wipe the last frame, every real pixel (at 125 percent the size in CSS pixels misses part of the last row, and the glow piles up there into a line)
    c.setTransform(dpr, 0, 0, dpr, 0, 0); // draw in CSS pixels
    const dt = Math.min(50, Math.max(0, input.time - last)); // time since the last frame
    last = input.time; // remember
    amp += ((input.playing ? 1 : 0) - amp) * (1 - Math.exp(-dt / 180)); // ease toward lively or calm (no jump when pausing)
    const ease = 1 - Math.exp(-dt / 450); // colours glide in about half a second
    const goalA = input.palette?.a ?? WHITE, goalB = input.palette?.b ?? WHITE; // wanted colours (white without a palette)
    for (let i = 0; i < 3; i++) { colA[i] += (goalA[i] - colA[i]) * ease; colB[i] += (goalB[i] - colB[i]) * ease; } // glide each channel
    show += ((input.palette ? 1 : 0) - show) * ease; // the show fades in or out
    level += (Math.min(1, Math.max(0, input.level ?? 0)) * (input.playing ? 1 : 0) - level) * (1 - Math.exp(-dt / 120)); // quick but smooth
    const pad = BLEED + 6; // room at both ends so knobs and thumbs are not cut off
    const p = Math.min(1, Math.max(0, input.progress)); // keep progress inside 0..1
    let on: string | CanvasGradient = ON; // plain white paint
    if (show > 0.01) { // the colour show: a gradient along the line that drifts slowly (colour a, then b, then a again)
      const rgb = (col: number[]): string => `rgb(${Math.round(col[0] + (255 - col[0]) * (1 - show))},${Math.round(col[1] + (255 - col[1]) * (1 - show))},${Math.round(col[2] + (255 - col[2]) * (1 - show))})`; // a colour, mixed toward white while the show fades
      const gr = c.createLinearGradient(pad, 0, w - pad, 0); // along the whole line
      const mid = 0.3 + 0.4 * (0.5 + 0.5 * Math.sin(input.time / 3500)); // where the partner colour peaks
      gr.addColorStop(0, rgb(colA)); gr.addColorStop(mid, rgb(colB)); gr.addColorStop(1, rgb(colA));
      on = gr;
    }
    const g: Geo = { x0: pad, x1: w - pad, px: pad + (w - 2 * pad) * p, cy: h / 2, w, h: boxH, amp, t: input.time, p, seed: hash(input.seed), on, level, show, a: colA, b: colB }; // all the facts in one box
    if (show > 0.02 && input.style !== "wavy") { c.shadowColor = `rgba(${Math.round(colA[0])},${Math.round(colA[1])},${Math.round(colA[2])},${0.8 * show})`; c.shadowBlur = 6 + 8 * level * amp; } // every other look glows softly (the wavy look does its own glow)
    switch (input.style) { // pick the look
      case "wavy": wavy(c, g); break; // flowing wave
      case "pixels": pixels(c, g); break; // little squares
      case "song": song(c, g); break; // sound-wave bars
      case "dots": dots(c, g); break; // row of dots
      case "ticks": ticks(c, g); break; // ruler marks
      case "pulse": pulse(c, g); break; // heartbeat
      case "dot": bar(c, g, true); break; // bar with a knob
      default: bar(c, g, false); // plain bar
    }
    c.shadowBlur = 0; // glow off again, so nothing leaks into the next frame
  };
}