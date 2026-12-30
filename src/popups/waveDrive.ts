// waveDrive.ts: makes the music pill's little waves follow the REAL sound. Each bar (or dot) listens to its own pitch range: bass on the left, treble on the right. Without fresh sound numbers (a plain browser, the settings preview) or while paused, style.css animates or rests them as before.

import { createBands, hearing } from "../soundBands"; // how loud each pitch range is, and "are numbers arriving?"
import { audioWatch } from "../audioWatch"; // the shared on / off of the sound feed from Rust

const read = createBands(); // our own reader, with its own memory
let waves: HTMLElement[] = []; // the waves to move (the main pill's and the side pill's)
let frame = 0; // the running frame request (0 = none)
let before = 0; // the time of the last frame

// Which wave is on screen right now?
const visible = (wave: HTMLElement) => wave.isConnected && (wave.closest(".mu-side") !== null || wave.closest(".on") !== null);

// Give a wave back to style.css.
function release(wave: HTMLElement): void {
  if (!wave.dataset.live) return; // it was not ours
  delete wave.dataset.live; // the CSS animation may run again
  for (const bar of wave.querySelectorAll<HTMLElement>("i")) bar.style.transform = bar.style.opacity = ""; // take our values away
}

// Move one wave for this frame. "now" = 16 loudness numbers from 0 to 1, bass first.
function move(wave: HTMLElement, now: number[]): void {
  const style = wave.closest<HTMLElement>("[data-wave]")?.dataset.wave ?? "bars"; // the chosen look
  const side = wave.classList.contains("mu-s-wave"); // the tiny wave of the side pill
  const count = side ? 3 : style === "lines" ? 6 : 4; // how many bars are on screen
  wave.dataset.live = "true"; // style.css stops its own animation
  wave.querySelectorAll<HTMLElement>("i").forEach((bar, i) => {
    if (i >= count) return; // a hidden bar
    const from = Math.floor((i * 15) / count); // this bar's first pitch range (the very highest one is nearly always silent, so it is left out)
    bar.style.opacity = ""; // only the dot square changes it (below)
    const v = Math.max(...now.slice(from, Math.floor(((i + 1) * 15) / count))); // the loudest in its share
    if (!side && style === "sine") bar.style.transform = `translateY(${3 - v * 6}px)`; // hopping dots: louder = higher
    else if (!side && style === "pulse") { // dot square: louder = bigger and brighter
      bar.style.transform = `scale(${0.55 + v * 0.55})`;
      bar.style.opacity = String(0.4 + v * 0.6);
    } else bar.style.transform = `scaleY(${0.2 + v * 0.8})`; // every kind of bar: louder = taller
  });
}

// One screen frame.
function tick(time: number): void {
  const now = read(time - before, true).now; // the loudness of each range
  before = time;
  const live = hearing(); // fresh numbers from Rust?
  for (const wave of waves) {
    if (live && visible(wave)) move(wave, now);
    else release(wave);
  }
  frame = requestAnimationFrame(tick);
}

// music.ts calls this after every change: "playing" = a song plays right now.
export function driveWaves(playing: boolean, targets: HTMLElement[]): void {
  waves = targets;
  audioWatch("wave", playing); // Rust listens to the speaker only while it is needed
  if (playing && !frame) {
    before = performance.now();
    frame = requestAnimationFrame(tick);
  } else if (!playing && frame) {
    cancelAnimationFrame(frame);
    frame = 0;
    waves.forEach(release); // paused: style.css shows the resting wave
  }
}
