// musicBars.ts: the BARS of the Music tab (Settings > Music > bottom edge effect = Bars).
// Bars stand on the island's bottom edge, mirrored: the two corners are the bass (tallest), the middle is the high notes.
// Every bar follows its own pitch range of the sound that is playing (Rust: spectrum.rs, message "audio-spectrum"). Nothing moves by itself.

import { listen } from "@tauri-apps/api/event";
import { glassSwell, SWELL_PX, SWELL_SPREAD } from "../glass/glass"; // where the island edge swells right now
import type { Palette } from "./coverColour"; // the two cover colours

const BANDS = 16; // bars per side (the same number as in spectrum.rs)
const CORNER = 135; // the tallest line at the corners (they reach up beside the cover and the buttons)
const MIDDLE = 22; // the tallest line in the middle (low, only dash caps and short lines)
const LINE = 3; // thin lines, like a pen stroke
const CAP_W = 10; // the falling dash on top of every line
const WHITE = [255, 255, 255];
const unit = (v: number): number => Math.min(1, Math.max(0, v));

export interface BarsInput { time: number; playing: boolean; level: number; beat: number; palette?: Palette | null }
// The size of the lines. The Music tab uses the defaults above; the music pill (popups/music.ts) passes small numbers because it is only 36px high.
export interface BarsLook { corner?: number; middle?: number; line?: number; capW?: number; inset?: number }

export function createBars(canvas: HTMLCanvasElement, look: BarsLook = {}): (input: BarsInput) => void {
  const CORNER_H = look.corner ?? CORNER, MIDDLE_H = look.middle ?? MIDDLE, LINE_W = look.line ?? LINE, CAP = look.capW ?? CAP_W, INSET = look.inset ?? 8; // this canvas's own numbers
  const ctx = canvas.getContext("2d")!;
  const colA = [255, 255, 255], colB = [255, 255, 255]; // colours right now (they glide)
  const heights = new Array<number>(BANDS).fill(0); // 0..1
  const caps = new Array<number>(BANDS).fill(0); // 0..1
  let bands: number[] = []; // newest decibels from Rust
  let heard = 0; // when they arrived
  let loudest = -20; // the loudest range lately: the bars are measured against it, so the volume setting does not matter
  let last = 0;
  listen<number[]>("audio-spectrum", (event) => { bands = event.payload; heard = performance.now(); }).catch(() => {});

  return ({ time, playing, palette }) => {
    const dt = Math.min(50, Math.max(0, time - last));
    last = time;
    const ease = 1 - Math.exp(-dt / 450);
    const goalA = palette?.a ?? WHITE, goalB = palette?.b ?? WHITE;
    for (let i = 0; i < 3; i++) { colA[i] += (goalA[i] - colA[i]) * ease; colB[i] += (goalB[i] - colB[i]) * ease; }
    const w = canvas.clientWidth, h = canvas.clientHeight, dpr = window.devicePixelRatio || 1;
    const notch = document.getElementById("notch");
    if (w < 8 || h < 8 || !notch) return; // tab hidden
    const bw = Math.round(w * dpr), bh = Math.round(h * dpr);
    if (canvas.width !== bw || canvas.height !== bh) { canvas.width = bw; canvas.height = bh; }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, bw, bh); // every real pixel
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const live = playing && performance.now() - heard < 300;
    if (live) loudest = Math.max(loudest - dt * 0.004, -45, ...bands);
    for (let i = 0; i < BANDS; i++) {
      const goal = live ? Math.pow(unit(((bands[i] ?? -120) - loudest + 32) / 32), 1.8) : 0; // only the top 32 decibels show
      heights[i] += (goal - heights[i]) * (1 - Math.exp(-dt / (goal > heights[i] ? 25 : 130))); // jump up, drop softly
      caps[i] = Math.max(heights[i], caps[i] - dt * 0.0007);
    }

    const nr = notch.getBoundingClientRect(), cr = canvas.getBoundingClientRect();
    const r = Math.min(parseFloat(getComputedStyle(notch).borderBottomLeftRadius) || 0, nr.width / 2, nr.height / 2);
    const x0 = nr.left - cr.left + INSET, x1 = nr.right - cr.left - INSET, edge = nr.bottom - cr.top;
    const gap = (x1 - x0) / (BANDS * 2), width = LINE_W;
    const swell = glassSwell();
    for (let n = 0; n < BANDS * 2; n++) {
      const band = n < BANDS ? n : BANDS * 2 - 1 - n; // mirrored: 0 (bass) at both corners
      const x = x0 + gap * (n + 0.5);
      const inCorner = Math.max(0, r - Math.min(x - x0 + INSET, x1 + INSET - x)); // how far into a rounded corner
      let base = edge - (r - Math.sqrt(Math.max(0, r * r - inCorner * inCorner))) - 3; // stand on the curve
      if (swell) {
        const dx = cr.left + x - swell.x, dy = cr.top + base - swell.y;
        base += swell.k * SWELL_PX * Math.exp(-(dx * dx + dy * dy) / (2 * SWELL_SPREAD * SWELL_SPREAD));
      }
      const tall = MIDDLE_H + (CORNER_H - MIDDLE_H) * Math.pow(1 - band / (BANDS - 1), 2);
      const k = band / (BANDS - 1);
      const c = colA.map((v, i) => Math.round(v + (colB[i] - v) * k));
      const len = 3 + tall * heights[band];
      ctx.fillStyle = `rgba(${c[0]},${c[1]},${c[2]},0.12)`; // faint glow around the thin line
      ctx.beginPath(); ctx.roundRect(x - width / 2 - 1.5, base - len - 1.5, width + 3, len + 3, width + 1.5); ctx.fill();
      ctx.fillStyle = `rgba(${c[0]},${c[1]},${c[2]},0.95)`;
      ctx.beginPath(); ctx.roundRect(x - width / 2, base - len, width, len, width / 2); ctx.fill();
      ctx.fillStyle = "rgba(255,255,255,0.8)"; // the falling dash
      ctx.beginPath(); ctx.roundRect(x - CAP / 2, base - 3 - tall * caps[band] - 4, CAP, 2, 1); ctx.fill();
    }
  };
}
