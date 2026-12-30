// pets.ts: the CAT and DOG Home widgets, our own pixel art. One letter is one square. Only the left half is written; the right half is its mirror. In December they wear a red hat.
import { el, widget } from "./islandwidgets"; // the shared widget frame

// The colour of each letter ("." = empty).
const INK: Record<string, string> = { o: "#3b2418", g: "#e8a04c", c: "#fbe8c4", w: "#fff", p: "#f08a95", b: "#2f7de1", d: "#7a4a2b", t: "#c98b52", k: "#1c120d", r: "#e53935" };
const CAT = [".oo.....", ".opo....", ".oppo...", ".ogggooo", "oggggggg", "ogcccccg", "occbwccc", "occbbccc", "opccccwp", "occcwwww", ".occcwww", "...occcc", "..occccw", "..occcww", "..ocwocw", "..oooooo"];
const DOG = ["........", "....oooo", "..oottww", ".oddottw", "odddottw", "odddtktw", "odddtktw", "oddotwww", ".oootwkk", "...owwwk", "...owwwp", "...orrrr", "..otttww", "..otttww", "..otwotw", "..oooooo"];
// The December hat, drawn over the top of the head.
const HAT = ["......ww", ".....orr", "....orrr", "...wwwww"];

// One square for every letter, on both halves. Eyes get their own class so they can blink.
function squares(rows: string[], top: number): string {
  return rows.map((row, y) => [...(row + [...row].reverse().join(""))].map((ink, x) => ink === "." ? "" : `<rect x="${x}" y="${y + top}" width="1.04" height="1.04" fill="${INK[ink]}"${"bk".includes(ink) && y < 8 ? ' class="eye"' : ""}/>`).join("")).join("");
}

// Make one pet. Under the eyes lies fur, so a blink shows fur and not a hole.
function pet(id: string, label: string, rows: string[], lid: string) {
  let box: HTMLElement;
  const under = rows.map((row, y) => y < 8 ? row.replace(/[bk]|w(?=c)/g, lid) : row);
  const art = `<svg viewBox="0 -1 16 18" shape-rendering="crispEdges">${squares(under, 0)}<g class="eyes">${squares(rows, 0).match(/<rect[^>]*class="eye"\/>/g)!.join("")}</g><g class="hat">${squares(HAT, -1)}</g></svg>`;
  return widget(id, label, () => (box = el("div", "pix", art)), 60_000, () => { box.dataset.hat = new Date().getMonth() === 11 ? "yes" : "no"; });
}

export const petWidget = pet("pet", "Cat", CAT, "c");
export const dogWidget = pet("dog", "Dog", DOG, "t");