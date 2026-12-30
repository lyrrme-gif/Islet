// pets.ts: the CAT and DOG Home widgets, our own pixel art. One letter is one square. Only the left half is written; the right half is its mirror. In December they wear a red hat.
import { el, widget } from "./islandwidgets"; // the shared widget frame

// The colour of each letter ("." = empty).
const INK: Record<string, string> = { o: "#3b2418", g: "#e8a04c", c: "#fbe8c4", w: "#fff", p: "#f08a95", b: "#2f7de1", d: "#7a4a2b", t: "#c98b52", k: "#1c120d", r: "#e53935", G: "#19b51e", y: "#ffd60a", h: "#fff", a: "#9a9a9e" };
const CAT = [".oo.....", ".opo....", ".oppo...", ".ogggooo", "oggggggg", "ogcccccg", "occbwccc", "occbbccc", "opccccwp", "occcwwww", ".occcwww", "...occcc", "..occccw", "..occcww", "..ocwocw", "..oooooo"];
const DOG = ["........", "....oooo", "..oottww", ".oddottw", "odddottw", "odddtktw", "odddtktw", "oddotwww", ".oootwkk", "...owwwk", "...owwwp", "...orrrr", "..otttww", "..otttww", "..otwotw", "..oooooo"];
// A cat peeking out of a Christmas tree, a bunny and a fox.
const TREE = [".......y", "......yy", ".....GGG", "....GGyr", "...GGkkk", "..yGkaaa", "...Gkahh", "..GGkhbh", "..Gykphh", ".GGGGkhk", "...Grkkk", "..GGGGGy", ".GyGGrGG", "yGGGyGGG", "....tttt", ".....aaa"];
const BUNNY = ["...oo...", "..owpo..", "..owpo..", "..owpo..", "...owooo", "..owwwww", "..owwwww", "..owbwww", "..opwwwk", "...owwww", "....oooo", "...owwww", "..owwwww", "..owwwww", "..owwoww", "...ooooo"];
const FOX = [".oo.....", ".ogo....", ".oggo...", ".ogggooo", "oggggggg", "oggggggg", "oggggbgg", "ohgggbgg", "ohhhgggk", ".ohhhhhh", "...ooooo", "..oggghh", "..oggghh", "..ogoghh", "..ogogoo", "..oooooo"];
// The December hat, drawn over the top of the head.
const HAT = ["......ww", ".....orr", "....orrr", "...wwwww"];

// One square for every letter, on both halves. Eyes get their own class so they can blink.
function squares(rows: string[], top: number): string {
  return rows.map((row, y) => [...(row + [...row].reverse().join(""))].map((ink, x) => ink === "." ? "" : `<rect x="${x}" y="${y + top}" width="1.04" height="1.04" fill="${INK[ink]}"${"bk".includes(ink) && y < 8 ? ' class="eye"' : ""}/>`).join("")).join("");
}

// Make one pet. Under the eyes lies fur, so a blink shows fur and not a hole.
function pet(id: string, label: string, rows: string[], lid: string, hat = true) {
  let box: HTMLElement;
  const under = rows.map((row, y) => y < 8 ? row.replace(/[bk]|w(?=c)/g, lid) : row);
  const art = `<svg viewBox="0 -1 16 18" shape-rendering="crispEdges">${squares(under, 0)}<g class="eyes">${squares(rows, 0).match(/<rect[^>]*class="eye"\/>/g)!.join("")}</g>${hat ? `<g class="hat">${squares(HAT, -1)}</g>` : ""}</svg>`;
  return widget(id, label, () => (box = el("div", "pix", art)), 60_000, () => { box.dataset.hat = new Date().getMonth() === 11 ? "yes" : "no"; });
}

export const petWidget = pet("pet", "Cat", CAT, "c");
export const dogWidget = pet("dog", "Dog", DOG, "t");
export const treeWidget = pet("tree", "Tree cat", TREE, "h", false); // it has its star, so no hat
export const bunnyWidget = pet("bunny", "Bunny", BUNNY, "w", false); // no hat: it would hide the ears
export const foxWidget = pet("fox", "Fox", FOX, "g", false); // no hat, for the same reason