// doneSound.ts: THE "DONE" SOUND. When the voice engine finishes DOING something (opens an app, plays a song, sets a timer ...), two soft rising notes play. The sound is made here in code, so there is no sound file.

// Hear the engine: every tool that ran sends a "tool" event.
import { onEngine } from "./engine";
// The settings: on / off and how loud.
import { getSetting } from "./settingsStore";

// Tools that only READ or ANSWER something. Nothing was done, so they stay silent. A tool not listed here makes the sound.
const SILENT = new Set(["selected_text", "now_playing", "get_status", "listen_summary", "pc_stats", "speed_test", "disk_space", "battery", "prayer_times", "network_speed", "top_apps", "memory_list", "translate", "search_cards", "weather_get", "calculate", "todo_list", "event_list", "clipboard_read", "shazam_identify"]);

// The browser's sound machine, made the first time it is needed.
let audio: AudioContext | null = null;
// When the last sound started, so one command that runs two tools sounds once.
let last = 0;

// Play the two notes now. Also used by the console test.
export function playDoneSound(): void {
  // Switched off in Settings.
  if (getSetting("doneSound") === "off") return;
  // Less than 0.7 s since the last one: skip.
  if (Date.now() - last < 700) return;
  last = Date.now(); // remember this one
  const ctx = audio ?? (audio = new AudioContext()); // make the sound machine once
  void ctx.resume(); // wake it if the browser put it to sleep
  const loudness = (Number(getSetting("doneSoundVolume")) / 100) * 0.3; // 100 percent is still gentle
  [[660, 0], [990, 0.09]].forEach(([pitch, delay]) => { // two notes: the second is higher and a moment later
    const note = ctx.createOscillator(); // makes a pure tone
    const fade = ctx.createGain(); // shapes its loudness
    const start = ctx.currentTime + delay; // when this note begins
    note.frequency.value = pitch; // how high it is
    fade.gain.setValueAtTime(0.0001, start); // starts silent (no click)
    fade.gain.exponentialRampToValueAtTime(Math.max(loudness, 0.0002), start + 0.012); // rises quickly
    fade.gain.exponentialRampToValueAtTime(0.0001, start + 0.28); // dies away like a small bell
    note.connect(fade).connect(ctx.destination); // tone, then loudness, then speakers
    note.start(start); // play
    note.stop(start + 0.3); // and end
  });
}

// Follow the engine. Called once from main.ts.
export function initDoneSound(): void {
  onEngine((event) => {
    // Only a tool that worked and that really did something.
    if (event.kind === "tool" && event.ok && !SILENT.has(event.name)) playDoneSound();
  });
}
