// soundLevel.ts: ONE reader of the speaker's loudness, shared by the Music tab and the music pill (task 123 step B). Before, only the tab had one.
// Rust sends the raw peak about 30 times a second ("audio-level", only while somebody asked through audioWatch). Here it becomes a number from 0 to 1 that is easy to draw with, plus a beat detector.

import { listen } from "@tauri-apps/api/event"; // hears the messages Rust sends

let level = 0; // how loud the sound is right now, 0..1
let loudest = 0.15; // the loudest reading lately; the level is measured against it, so a quiet volume setting still moves the picture

listen<number>("audio-level", (event) => { // Rust sends the speaker's peak
  const raw = Math.sqrt(Math.max(0, event.payload)); // the square root lifts quiet sounds, like our ears do
  loudest = Math.max(raw, loudest * 0.997, 0.12); // the reference falls very slowly (about 8 seconds to halve), never below 0.12 so silence stays silent
  level = Math.min(1, raw / loudest); // 1 = as loud as it has been lately
}).catch(() => {}); // ignored in a plain browser

// The loudness right now, 0..1.
export function soundLevel(): number {
  return level; // the latest reading
}

// Forget the loudness (called when nobody listens any more, so the next start does not begin with a stale value).
export function resetSoundLevel(): void {
  level = 0; // silent again
}

// A beat detector: one per place that wants a beat (the tab, the pill), so each keeps its own memory.
export function createBeat(): (time: number, dt: number, playing: boolean, allowed: boolean) => number {
  let beat = 0; // 1 right at a beat, fading to 0
  let average = 0; // the level's own slow average (a beat is a level well above it)
  let at = -1000; // when the last beat happened
  return (time, dt, playing, allowed) => { // called on every frame; returns the beat strength 0..1
    average += (level - average) * (1 - Math.exp(-dt / 450)); // the slow average
    beat *= Math.exp(-dt / 200); // the beat fades
    if (allowed && playing && level > 0.22 && level - average > 0.12 && time - at > 220) { beat = 1; at = time; } // the sound jumps above its own average: a beat (never twice within 220 ms)
    if (!allowed) beat = 0; // nothing wants a beat: none
    return beat; // hand it back
  };
}
