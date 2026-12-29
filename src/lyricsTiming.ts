// lyricsTiming.ts: makes lyrics show EARLIER or LATER. Two numbers are added: one for every song (Settings > Music > "Lyrics timing") and one saved for each song (the buttons on the Music tab's lyrics).
// Above 0 = the words show earlier. Below 0 = later.
import { getSetting } from "./settingsStore"; // reads the setting for every song

const STORE = "islet-lyric-offsets"; // where the per-song seconds are saved (the backup file copies every "islet" key)
export const SHIFT_STEP = 0.25; // one button press, in seconds
const LIMIT = 10; // never more than this many seconds either way

function saved(): Record<string, number> { // all songs that have their own timing: "title|artist" -> seconds
  try { return JSON.parse(localStorage.getItem(STORE) ?? "{}") ?? {}; } // read what is saved
  catch { return {}; } // broken or blocked: act as if nothing is saved
}

export function songShift(key: string): number { // this song's own seconds (0 = none)
  return Number(saved()[key]) || 0; // anything unreadable counts as 0
}

export function setSongShift(key: string, seconds: number): void { // save this song's seconds
  const all = saved(); // the other songs stay
  const clean = Math.max(-LIMIT, Math.min(LIMIT, seconds)); // inside the limits
  if (clean) all[key] = clean; else delete all[key]; // 0 is the normal timing, so nothing needs saving
  try { localStorage.setItem(STORE, JSON.stringify(all)); } catch { /* storage full or blocked: nothing to do */ }
  window.dispatchEvent(new Event("lyric-timing")); // tell the pill to look again
}

export function shiftMs(key: string): number { // the total for this song, in milliseconds
  return ((Number(getSetting("musicLyricOffset")) || 0) + songShift(key)) * 1000; // every song + this song
}
