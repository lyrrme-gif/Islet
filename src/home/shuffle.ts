// shuffle.ts: the shuffle button of Home edit mode. It picks widgets by chance and lays them out, a new way each time.
import { GAP, limitsFor, type Metrics, type Placement } from "./layout"; // the gap, the size limits and the types
import type { Widget } from "./widgets"; // what a widget is

// The same list in a random order (every order is equally likely).
function mixed<T>(list: T[]): T[] {
  const out = [...list]; // a copy, so the real list stays as it is
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1)); // any place up to this one
    [out[i], out[j]] = [out[j], out[i]]; // swap the two
  }
  return out;
}

// Every size this widget may have here, in pixels (its own sizes only, so the page never has to change them).
function sizesOf(widget: Widget, m: Metrics): { w: number; h: number }[] {
  const lim = limitsFor(widget, m); // its smallest and biggest size
  return (widget.shapes ?? widget.sizes)
    .map((s) => ({ w: Math.round(s.cols * m.cellW + (s.cols - 1) * GAP), h: Math.round(s.rows * m.cellH + (s.rows - 1) * GAP) })) // cells to pixels
    .filter((s) => s.w >= lim.minW && s.w <= lim.maxW && s.h >= lim.minH && s.h <= lim.maxH); // only allowed ones
}

// One column of the board: the tiles in it (top to bottom), its width and the height they use.
type Column = { tiles: Placement[]; w: number; h: number };

// One random layout that is no wider than "budget". Widgets of the same width share a column when the height allows.
function deal(catalog: Widget[], m: Metrics, budget: number): Placement[] {
  const columns: Column[] = []; // left to right
  let width = -GAP; // the width used so far (no gap before the first column)
  for (const widget of mixed(catalog)) {
    const size = mixed(sizesOf(widget, m))[0]; // one of its sizes, by chance
    if (!size) continue; // none fits this screen
    const tile: Placement = { id: widget.id, x: 0, y: 0, w: size.w, h: size.h };
    const under = columns.find((c) => c.w === size.w && c.h + GAP + size.h <= m.maxH); // a column with room below
    if (under) {
      under.tiles.push(tile);
      under.h += GAP + size.h;
    } else if (width + GAP + size.w <= budget) {
      columns.push({ tiles: [tile], w: size.w, h: size.h }); // a new column on the right
      width += GAP + size.w;
    }
  }
  // Give every tile its place: each column sits in the middle of the height.
  let x = 0;
  for (const column of columns) {
    let y = Math.floor((m.maxH - column.h) / 2);
    for (const tile of column.tiles) {
      Object.assign(tile, { x, y });
      y += tile.h + GAP; // the next one goes below
    }
    x += column.w + GAP; // the next column goes to the right
  }
  return columns.flatMap((c) => c.tiles);
}

// A short text that is the same only for the same widgets in the same places.
const stamp = (list: Placement[]): string => list.map((p) => `${p.id},${p.x},${p.y},${p.w},${p.h}`).sort().join(";");

// A new random layout, never the same as the one on screen. "base" = the width of the normal island.
export function shuffled(catalog: Widget[], m: Metrics, now: Placement[], base: number): Placement[] {
  let next = now;
  for (let tries = 0; tries < 10 && stamp(next) === stamp(now); tries++) {
    const budget = base + Math.random() * Math.max(0, m.maxW - base); // somewhere between normal and widest
    next = deal(catalog, m, budget);
  }
  return next;
}
