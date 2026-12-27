import { createWave } from "../tabs/musicWave"; // the Music tab's wave
// rainmeter.ts: see-through widgets in the style of well known desktop skins (no card, no glass).
import { listen } from "@tauri-apps/api/event"; // Rust messages
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { isAppOff, isBrowser } from "../musicList"; // which apps are browsers or switched off
import { getSetting } from "../settingsStore"; // the "Music only" switch
// Our own thin capital letters, one list of pen strokes per letter, in a box 10 wide and 14 high (only the letters day names use).
const LETTERS: Record<string, string> = {
  A: "M0 14L5 0L10 14", D: "M0 3V14H4C13 14 13 0 4 0H0", E: "M10 0H0M0 7H8M0 14H10", F: "M10 0H0M0 6V14", H: "M0 0V14M10 3V14M0 7H10", // A D E F H
  I: "M5 0V14", M: "M0 14L1 0L5 9L9 0L10 14", N: "M0 14V0L10 14V3", O: "M3 0H7Q10 0 10 4V10Q10 14 7 14H3Q0 14 0 10V6", R: "M0 14V4M0 0H6C11 0 11 7 6 7H3L10 14", // I M N O R
  S: "M10 0H3C-1 0 -1 7 3 7H7C11 7 11 14 7 14H0", T: "M0 0H10M5 3V14", U: "M0 0V10Q0 14 4 14H6Q10 14 10 10V0", W: "M0 0L2 14L5 5L8 14L10 0", Y: "M0 0L5 7L10 0M5 10V14", // S T U W Y
};
// A word as a drawing: each letter 26 steps after the one before.
const spell = (word: string) => `<svg viewBox="-2 -2 ${word.length * 26 - 12} 18">${[...word].map((l, i) => `<path transform="translate(${i * 26} 0)" d="${LETTERS[l]}"/>`).join("")}</svg>`;
// Run now and then every second.
const each = (run: (now: Date) => void) => { run(new Date()); window.setInterval(() => run(new Date()), 1000); };

export const SKINS: Record<string, (card: HTMLElement) => void> = {
  // The Music tab's own mountain wave (src/tabs/musicWave.ts), moved by whatever the speakers play.
  visualizer: (card) => {
    card.innerHTML = '<div id="notch"><canvas></canvas></div>'; // the wave looks for a box called "notch" to stand in
    const box = card.querySelector<HTMLElement>("#notch")!, canvas = box.querySelector("canvas")!;
    box.getBoundingClientRect = () => { const c = canvas.getBoundingClientRect(); return new DOMRect(c.left, c.top, canvas.clientWidth, 140); }; // flat bottom edge 140 px down the canvas, even when shrunk
    const draw = createWave(canvas, 2.3); // taller hills than on the island
    let level = 0; // loudness, 0 to 1
    void listen<number>("audio-level", ({ payload }) => { level = payload; }).catch(() => {});
    let music = false; // is a music player (not a browser) playing?
    const ask = async () => { // the same rule as the music widget
      const snap = await invoke<{ sessions: { app: string; status: string; kind?: string }[] }>("media_snapshot").catch(() => null); // who plays
      music = !!snap?.sessions.some((s) => s.status === "playing" && !isBrowser(s.app) && !isAppOff(s.app) && !(getSetting("musicOnly") === "on" && s.kind === "video")); // browsers never count
    };
    void ask(); window.setInterval(() => void ask(), 1000); // look once a second
    let loudAt = 0, drawn = ""; // when the wave last moved, and the size it was drawn at
    const step = (time: number) => { requestAnimationFrame(step); if (document.body.style.visibility === "hidden") return; /* hidden inside an app: draw nothing */ const loud = music ? level : 0; /* browser sound alone leaves the wave flat */ const size = `${canvas.clientWidth}x${canvas.clientHeight}`; if (loud > 0.005) loudAt = time; if (time - loudAt > 2000 && size === drawn) return; /* flat and settled: keep the last picture */ drawn = size; draw({ time, playing: loud > 0.005, level: loud, palette: { a: [255, 255, 255], b: [255, 255, 255] } }); }; // always white
    requestAnimationFrame(step);
  },
  // The huge spaced day name, the date and the time under it.
  day: (card) => each((now) => {
    card.innerHTML = `${spell(now.toLocaleDateString("en-GB", { weekday: "long" }).toUpperCase())}<b>${now.toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" }).toUpperCase()}.</b><span>- ${now.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" })} -</span>`;
  }),

};
