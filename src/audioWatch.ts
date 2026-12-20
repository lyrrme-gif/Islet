// audioWatch.ts: ONE switch for the sound feed from Rust ("audio-level" and "audio-spectrum", see src-tauri/src/audiolevel.rs).
// Rust only reads the speaker while somebody asked for it. Two places want it: the Music tab (wave / bars) and the music pill (bars along its bottom edge).
// Each asks under its own name; the feed is on while at least one name wants it and goes off when the last one lets go, so one cannot switch it off under the other.

import { invoke } from "@tauri-apps/api/core";

const owners = new Set<string>(); // who wants the feed right now
let on = false; // what Rust was told last

// owner = a short name of the asker ("tab", "pill"); want = true to ask for the feed, false to let go.
export function audioWatch(owner: string, want: boolean): void {
  if (want) owners.add(owner); else owners.delete(owner); // remember who wants it
  const wanted = owners.size > 0; // anybody?
  if (wanted === on) return; // nothing changed for Rust
  on = wanted; // remember
  invoke("audio_level_watch", { on: wanted }).catch(() => {}); // tell Rust (ignored in a plain browser)
}
