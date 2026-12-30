// clock.ts: the two CLOCK Home widgets. "Art clock" is a dark round face with huge cream numbers; "Classic clock" is a white face with all twelve numbers. Both are drawn as SVG, so every edge is soft. The chip on the face shows the second city (Settings > Home), or the date when that is "None".
import type { Widget } from "./widgets"; // what a widget is
import { getSetting } from "../settingsStore"; // one saved setting

// A hand from the middle: its name, how long it reaches up, how short it reaches down.
const hand = (name: string, up: number, down: number) => `<line class="hand ${name}" x1="50" y1="${50 + down}" x2="50" y2="${50 - up}"/>`;
// The three hands and the pin in the middle.
const HANDS = `${hand("hour", 23, 4)}${hand("minute", 34, 5)}${hand("second", 39, 9)}<circle class="pin" cx="50" cy="50" r="2.4"/>`;
// The place of a point on a circle, "turn" being 0 to 1 starting at the top.
const at = (turn: number, r: number) => ({ x: 50 + r * Math.sin(turn * 2 * Math.PI), y: 50 - r * Math.cos(turn * 2 * Math.PI) });

// The art face: a glass plate, four very big wavy numbers (our own drawing) that run off the round edge, and a small dark label.
const digit = (d: string, x: number, y: number) => `<path transform="translate(${x} ${y}) scale(1.15)" d="${d}"/>`; // one number stroke, placed and enlarged
const ART = `<defs><radialGradient id="clock-glass" cx="0.35" cy="0.2" r="0.9"><stop offset="0" stop-color="#4a4a50"/><stop offset="0.55" stop-color="#1c1c20"/><stop offset="1" stop-color="#101013"/></radialGradient></defs><clipPath id="clock-art-cut"><circle cx="50" cy="50" r="49"/></clipPath><circle class="plate" cx="50" cy="50" r="49"/><g class="big" clip-path="url(#clock-art-cut)">` +
  digit("M2 6C6 6 9 3 10 1C7 9 11 17 8 25", 29, 1) + // 1
  digit("M2 7C3 0 15-1 14 7C13 14 4 17 2 24C7 21 10 27 16 23", 49, 1) + // 2
  digit("M3 3C10-2 18 5 8 12C19 11 17 28 2 23", 76, 35) + // 3
  digit("M13 2C4 5 0 17 4 22C9 29 18 21 13 15C10 11 4 14 3 18", 40, 70) + // 6
  digit("M13 8C12-1 1 2 3 10C5 16 13 13 13 7C15 15 11 23 3 25", 4, 35) + // 9
  `</g><rect class="tag" x="32" y="61.5" width="36" height="9" rx="2.5"/>`;
// The classic face: the plate, sixty small marks and the numbers 1 to 12.
const CLASSIC = `<circle class="plate" cx="50" cy="50" r="49"/>` +
  Array.from({ length: 60 }, (_, i) => { const a = at(i / 60, 46.5), b = at(i / 60, i % 5 ? 44.8 : 43); return `<line class="mark" x1="${a.x}" y1="${a.y}" x2="${b.x}" y2="${b.y}"/>`; }).join("") +
  Array.from({ length: 12 }, (_, i) => { const p = at((i + 1) / 12, 36); return `<text x="${p.x}" y="${p.y}">${i + 1}</text>`; }).join("");

// Turn the hands to now and write the chip.
function paint(box: HTMLElement): void {
  const now = new Date();
  const seconds = now.getSeconds();
  const minutes = now.getMinutes() + seconds / 60;
  const turns: Record<string, number> = { hour: ((now.getHours() % 12) + minutes / 60) * 30, minute: minutes * 6, second: seconds * 6 };
  for (const name in turns) box.querySelector(`.hand.${name}`)!.setAttribute("transform", `rotate(${turns[name]} 50 50)`);
  // The second hand can be hidden in the settings.
  box.dataset.seconds = getSetting("clockSeconds") === "off" ? "off" : "on";
  // The chip: the second city's time, or today's date.
  const zone = String(getSetting("clockCity"));
  const chip = zone === "off"
    ? now.toLocaleDateString("en", { weekday: "short", month: "short", day: "numeric" })
    : `${zone.split("/")[1].replace("_", " ")} ${now.toLocaleTimeString("en-GB", { timeZone: zone, hour: "2-digit", minute: "2-digit", hour12: getSetting("clockFormat") === "12" })}`;
  box.querySelector(".chip")!.textContent = chip;
}

// Make one of the two clocks.
function clock(id: string, label: string, look: string, face: string, widest: number): Widget { // widest = the most columns it may cover
  let box: HTMLElement;
  let timer = 0;
  return {
    id,
    label,
    sizes: [{ id: "small", cols: 1, rows: 1 }, { id: "medium", cols: 2, rows: 2 }, { id: "big", cols: widest, rows: 2 }], // when widest is 2, "big" is the same as "medium": one large size only
    limits: { minCols: 1, minRows: 1, maxCols: widest, maxRows: 2 }, // never wider than that
    build: () => {
      box = document.createElement("div");
      box.className = `wclk ${look}`;
      box.innerHTML = `<svg viewBox="0 0 100 100">${face}<text class="chip" x="50" y="66"></text>${HANDS}</svg>`;
      paint(box);
      return box;
    },
    // On screen: move the hands. Off screen: nothing runs.
    setActive: (on) => {
      clearInterval(timer);
      if (!on) return;
      paint(box);
      timer = window.setInterval(() => paint(box), 250);
    },
  };
}

// The id "clock" stays, so a saved layout keeps its place.
export const clockWidget = clock("clock", "Art clock", "art", ART, 2); // round face: a wider tile only adds empty sides
export const classicClockWidget = clock("dialclock", "Classic clock", "classic", CLASSIC, 3); // still has the wide size