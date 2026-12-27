// rainmeter.ts: see-through widgets in the style of well known desktop skins (no card, no glass).
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { listen } from "@tauri-apps/api/event"; // Rust messages
import { loadItems } from "../edgeItems"; // the dock's app list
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
  // Bars that dance with whatever the speakers play (Rust sends the loudness of each pitch).
  visualizer: (card) => {
    card.innerHTML = Array.from({ length: 40 }, (_, i) => `<i style="height:${8 + 22 * Math.abs(Math.sin(i / 4))}%"></i>`).join(""); // a resting wave
    const bars = [...card.querySelectorAll("i")]; // the bars
    let loudest = -20; // the loudest pitch lately: bars are measured against it, so the volume setting does not matter
    void listen<number[]>("audio-spectrum", ({ payload }) => { // decibels, one per pitch range
      loudest = Math.max(loudest - 0.15, -45, ...payload); // follows the music down slowly
      bars.forEach((bar, i) => { const level = Math.max(0, Math.min(1, ((payload[Math.floor((i * payload.length) / bars.length)] ?? -120) - loudest + 32) / 32)); bar.style.height = `${Math.max(3, level ** 1.8 * 100)}%`; }); // only the top 32 decibels show
    }).catch(() => {});
  },
  // The apps of the left edge dock as a row of icons; a click opens one.
  apps: (card) => {
    let shown = ""; // the list on screen
    each(() => {
      const items = loadItems("left").flatMap((item) => (item.kind === "app" ? [item] : [])); // apps only
      if (JSON.stringify(items) === shown) return; // nothing changed
      shown = JSON.stringify(items);
      card.textContent = items.length ? "" : "Add apps in Settings > Edge docks"; // empty hint
      for (const item of items) {
        const button = card.appendChild(document.createElement("button")); // one app
        button.title = item.label; button.textContent = (item.label[0] ?? "?").toUpperCase(); // a letter until the icon comes
        button.onclick = () => void invoke("shortcut_open", { target: item.target });
        void invoke<string | null>("shortcut_icon", { target: item.target }).then((url) => { if (url) button.innerHTML = `<img alt="" draggable="false" src="${url}">`; }).catch(() => {}); // the real icon
      }
    });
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
