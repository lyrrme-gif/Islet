// soundBands.ts: how loud each PITCH RANGE is right now, ready to draw. Rust sends 16 decibel numbers, bass first ("audio-spectrum", see src-tauri/src/spectrum.rs).

import { listen } from "@tauri-apps/api/event"; // hears the messages Rust sends

const COUNT = 16; // how many ranges arrive (the same number as in spectrum.rs)

// Three copies of the same 16 numbers, each from 0 to 1: "now" jumps with the sound, "mid" and "back" fall more slowly (for the layers behind).
export interface Bands { now: number[]; mid: number[]; back: number[] }

let raw: number[] = []; // the newest decibels from Rust
let heard = -1000; // when they arrived

listen<number[]>("audio-spectrum", (event) => { raw = event.payload; heard = performance.now(); }).catch(() => {}); // remember them (ignored in a plain browser)

// Are fresh numbers arriving from Rust right now?
export const hearing = (): boolean => performance.now() - heard < 300;

// Makes one reader with its own memory. Call it on every frame.
export function createBands(): (dt: number, playing: boolean) => Bands {
  const out: Bands = { now: new Array<number>(COUNT).fill(0), mid: new Array<number>(COUNT).fill(0), back: new Array<number>(COUNT).fill(0) }; // all silent at the start
  let loudest = -20; // the loudest range lately: the others are measured against it, so the volume setting does not matter
  return (dt, playing) => { // dt = milliseconds since the last frame
    const live = playing && performance.now() - heard < 300; // a song plays and fresh numbers are arriving
    if (live) loudest = Math.max(loudest - dt * 0.004, -45, ...raw); // falls slowly, never below -45, so near silence stays flat
    for (let i = 0; i < COUNT; i++) { // every range
      const goal = live ? Math.pow(Math.min(1, Math.max(0, ((raw[i] ?? -120) - loudest + 32) / 32)), 1.8) : 0; // only the top 32 decibels show; the power makes the peaks stand out
      const ease = (value: number, up: number, down: number) => value + (goal - value) * (1 - Math.exp(-dt / (goal > value ? up : down))); // move toward the goal: one speed up, another down
      out.now[i] = ease(out.now[i], 30, 140); // jumps up, drops softly
      out.mid[i] = ease(out.mid[i], 60, 280); // a little behind
      out.back[i] = ease(out.back[i], 110, 480); // the slowest
    }
    return out; // hand them over
  };
}

// The height (0..1) at place u (0 = left end, bass; 1 = right end, treble), blended smoothly between the two nearest ranges.
export function bandAt(values: number[], u: number): number {
  const f = Math.min(COUNT - 1, Math.max(0, u * COUNT - 0.5)); // the place counted in ranges
  const i = Math.floor(f); // the range on the left
  const k = (1 - Math.cos(Math.PI * (f - i))) / 2; // a soft step toward the range on the right, so there are no corners
  return values[i] + (values[Math.min(COUNT - 1, i + 1)] - values[i]) * k; // the blend
}
