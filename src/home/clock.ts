// clock.ts: the two CLOCK Home widgets. "Art clock" is a dark round face with huge cream numbers; "Classic clock" is a white face with all twelve numbers. Both are drawn as SVG, so every edge is soft. The chip on the face shows the second city (Settings > Home), or the date when that is "None".
import type { Widget } from "./widgets"; // what a widget is
import { getSetting } from "../settingsStore"; // one saved setting

// A hand from the middle: its name, how long it reaches up, how short it reaches down.
const hand = (name: string, up: number, down: number) => `<line class="hand ${name}" x1="50" y1="${50 + down}" x2="50" y2="${50 - up}"/>`;
// The three hands and the pin in the middle.
const HANDS = `${hand("hour", 23, 4)}${hand("minute", 34, 5)}${hand("second", 39, 9)}<circle class="pin" cx="50" cy="50" r="2.4"/>`;
// The place of a point on a circle, "turn" being 0 to 1 starting at the top.
const at = (turn: number, r: number) => ({ x: 50 + r * Math.sin(turn * 2 * Math.PI), y: 50 - r * Math.cos(turn * 2 * Math.PI) });

// The art face: four very big numbers that run off the round edge.
const ART = `<clipPath id="clock-art-cut"><circle cx="50" cy="50" r="49"/></clipPath><circle class="plate" cx="50" cy="50" r="49"/><g class="big" clip-path="url(#clock-art-cut)"><text x="50" y="17">12</text><text x="86" y="52">3</text><text x="50" y="87">6</text><text x="14" y="52">9</text></g>`;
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
function clock(id: string, label: string, look: string, face: string): Widget {
  let box: HTMLElement;
  let timer = 0;
  return {
    id,
    label,
    sizes: [{ id: "small", cols: 1, rows: 1 }, { id: "medium", cols: 2, rows: 2 }, { id: "big", cols: 3, rows: 2 }],
    limits: { minCols: 1, minRows: 1, maxCols: 3, maxRows: 2 },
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
export const clockWidget = clock("clock", "Art clock", "art", ART);
export const classicClockWidget = clock("dialclock", "Classic clock", "classic", CLASSIC);