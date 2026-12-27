import { createWave } from "../tabs/musicWave"; // the Music tab's wave
// rainmeter.ts: see-through widgets in the style of well known desktop skins (no card, no glass).
import { listen } from "@tauri-apps/api/event"; // Rust messages
// Our own thin capital letters, one list of pen strokes per letter, in a box 10 wide and 14 high (only the letters day names use).
const LETTERS: Record<string, string> = {
  A: "M0 14L5 0L10 14", D: "M0 3V14H4C13 14 13 0 4 0H0", E: "M10 0H0M0 7H8M0 14H10", F: "M10 0H0M0 6V14", H: "M0 0V14M10 3V14M0 7H10", // A D E F H
  I: "M5 0V14", M: "M0 14L1 0L5 9L9 0L10 14", N: "M0 14V0L10 14V3", O: "M3 0H7Q10 0 10 4V10Q10 14 7 14H3Q0 14 0 10V6", R: "M0 14V4M0 0H6C11 0 11 7 6 7H3L10 14", // I M N O R
  S: "M10 0H3C-1 0 -1 7 3 7H7C11 7 11 14 7 14H0", T: "M0 0H10M5 3V14", U: "M0 0V10Q0 14 4 14H6Q10 14 10 10V0", W: "M0 0L2 14L5 5L8 14L10 0", Y: "M0 0L5 7L10 0M5 10V14", // S T U W Y
};
// A word as a drawing: each letter 26 steps after the one before.
const spell = (word: string) => `<svg viewBox="-2 -2 ${word.length * 26 - 12} 18">${[...word].map((l, i) => `<path transform="translate(${i * 26} 0)" d="${LETTERS[l]}"/>`).join("")}</svg>`;
const HOURS = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"]; // hour names
const PAST = ["o'clock", "five past", "ten past", "quarter past", "twenty past", "twenty five past", "half past", "twenty five to", "twenty to", "quarter to", "ten to", "five to"]; // one per 5 minutes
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
    const step = (time: number) => { requestAnimationFrame(step); draw({ time, playing: level > 0.005, level, palette: { a: [255, 255, 255], b: [255, 255, 255] } }); }; // always white
    requestAnimationFrame(step);
  },
  // The huge spaced day name, the date and the time under it.
  day: (card) => each((now) => {
    card.innerHTML = `${spell(now.toLocaleDateString("en-GB", { weekday: "long" }).toUpperCase())}<b>${now.toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" }).toUpperCase()}.</b><span>- ${now.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" })} -</span>`;
  }),
  // The time said in words.
  words: (card) => each((now) => {
    const step = Math.round(now.getMinutes() / 5), hour = HOURS[(now.getHours() + (step > 6 ? 1 : 0)) % 12]; // nearest 5 minutes; "to" names the next hour
    const phrase = PAST[step % 12]; // the words for the minutes
    card.innerHTML = `<span>it is</span>${step % 12 ? `<span>${phrase}</span><b>${hour}</b>` : `<b>${hour}</b><span>${phrase}</span>`}`;
  }),
  // Three rings that fill: hours, minutes, seconds.
  halo: (card) => each((now) => {
    const ring = (r: number, part: number) => `<circle cx="60" cy="60" r="${r}" class="back"/><circle cx="60" cy="60" r="${r}" pathLength="100" stroke-dasharray="${part * 100} 100" transform="rotate(-90 60 60)"/>`; // faint ring + filled part
    card.innerHTML = `<svg viewBox="0 0 120 120">${ring(56, now.getSeconds() / 60)}${ring(49, now.getMinutes() / 60)}${ring(42, (now.getHours() % 12) / 12)}<text x="60" y="67">${now.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}</text></svg>`;
  }),
};
