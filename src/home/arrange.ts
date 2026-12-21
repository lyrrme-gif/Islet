// arrange.ts: places all widgets by itself. It is used by the arrange button on the edit shelf, and as a rescue when tiles would lie on top of each other.
import { OPEN_SIZE } from "../settings"; // the normal open island size
import { GAP, footprint, limitsFor, type Metrics, type Placement } from "./layout"; // the gap, the natural sizes, the size limits and the types
import type { Widget } from "./widgets"; // what a widget is

// The looks a layout can have. Each says which size the tile at place i starts with: 0 = big, 1 = medium, 2 = small.
export const STYLES: Array<(i: number) => number> = [
  () => 1, // all medium
  () => 2, // all small, two rows
  (i) => (i === 0 ? 0 : 2), // one big tile, the rest small
  (i) => (i % 2 === 0 ? 1 : 2), // medium and small in turn
];

// Pack the tiles into columns, left to right, in the given order (ids), or else the order they have now. Tiles start at the size the style says and are made smaller one by one until everything fits. Small tiles share a column. Changes the list in place; false = it cannot fit, nothing changed.
export function arrange(list: Placement[], catalog: Widget[], m: Metrics, style = 0, order?: string[]): boolean {
  // One entry per tile, in reading order (left to right, then top to bottom), with the four sizes it can try.
  const sorted = [...list].sort((a, b) => (order ? order.indexOf(a.id) - order.indexOf(b.id) : a.x - b.x || a.y - b.y));
  const items = sorted.flatMap((place, index) => {
    const widget = catalog.find((w) => w.id === place.id); // the widget of this tile
    if (!widget) return []; // unknown widget: leave it out
    const lim = limitsFor(widget, m); // its smallest and biggest size
    const keep = (s: { w: number; h: number }) => ({ w: Math.max(lim.minW, Math.min(lim.maxW, s.w)), h: Math.max(lim.minH, Math.min(lim.maxH, s.h)) }); // hold a size inside those limits
    const sizes = [keep(footprint(widget, "big", m)), keep(footprint(widget, "medium", m)), keep(footprint(widget, "small", m)), { w: lim.minW, h: lim.minH }]; // big, medium, small, smallest
    return [{ place, lim, sizes, step: STYLES[style % STYLES.length](index) }]; // step = which of the four sizes it uses now
  });
  type Item = (typeof items)[number]; // the shape of one entry
  const size = (i: Item) => i.sizes[i.step]; // the size it uses now
  // Stack the tiles into columns: a tile goes under the one before it when the height allows, else it starts a new column.
  const columns = (): Item[][] => {
    const cols: Item[][] = []; // the columns so far
    let used = 0; // the height used in the last column
    for (const item of items) {
      const h = size(item).h; // this tile's height
      if (cols.length > 0 && used + GAP + h <= m.maxH) {
        cols[cols.length - 1].push(item); // it fits under the one before
        used += GAP + h;
      } else {
        cols.push([item]); // a new column
        used = h;
      }
    }
    return cols;
  };
  const widthOf = (col: Item[]) => Math.max(...col.map((i) => size(i).w)); // a column is as wide as its widest tile
  const total = (cols: Item[][]) => cols.reduce((sum, col) => sum + widthOf(col) + GAP, -GAP); // all columns plus the gaps between them
  let cols = columns(); // first try: the style's own sizes
  while (total(cols) > m.maxW) {
    // Too wide: make one tile smaller. The least shrunk first, then the widest, then the last one.
    const next = items.filter((i) => i.step < 3).reverse().sort((a, b) => a.step - b.step || size(b).w - size(a).w)[0];
    if (!next) return false; // everything is already at its smallest: give up
    next.step++; // one size smaller
    cols = columns(); // pack again
  }
  let x = Math.max(0, Math.floor((OPEN_SIZE.width - 44 - total(cols)) / 2)); // a narrow layout sits in the middle of the normal island (44 = the page padding)
  for (const col of cols) {
    const width = widthOf(col); // this column's width
    const spare = m.maxH - col.reduce((sum, i) => sum + size(i).h + GAP, -GAP); // height still empty in this column
    let y = 0; // the top of the next tile
    for (const item of col) {
      const w = Math.min(width, item.lim.maxW); // fill the column's width, within the widget's limit
      const h = Math.min(size(item).h + Math.floor(spare / col.length), item.lim.maxH); // share the empty height
      Object.assign(item.place, { x, y, w, h }); // write the tile's new place
      y += h + GAP; // the next one goes below
    }
    x += width + GAP; // the next column goes to the right
  }
  return true;
}
