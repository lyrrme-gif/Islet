// arrange.ts: places all widgets by itself. It is used by the arrange button on the edit shelf, and as a rescue when tiles would lie on top of each other.
import { GAP, footprint, limitsFor, type Metrics, type Placement } from "./layout"; // the gap, the natural sizes, the size limits and the types
import type { Widget } from "./widgets"; // what a widget is

// Pack the tiles into columns, left to right, keeping the order they have now. Tiles start at their medium size and are made smaller one by one until everything fits. Small tiles share a column. Changes the list in place; false = it cannot fit, nothing changed.
export function arrange(list: Placement[], catalog: Widget[], m: Metrics): boolean {
  // One entry per tile, in reading order (left to right, then top to bottom), with the three sizes it can try.
  const items = [...list].sort((a, b) => a.x - b.x || a.y - b.y).flatMap((place) => {
    const widget = catalog.find((w) => w.id === place.id); // the widget of this tile
    if (!widget) return []; // unknown widget: leave it out
    const lim = limitsFor(widget, m); // its smallest and biggest size
    const keep = (s: { w: number; h: number }) => ({ w: Math.max(lim.minW, Math.min(lim.maxW, s.w)), h: Math.max(lim.minH, Math.min(lim.maxH, s.h)) }); // hold a size inside those limits
    const sizes = [keep(footprint(widget, "medium", m)), keep(footprint(widget, "small", m)), { w: lim.minW, h: lim.minH }]; // medium, small, smallest
    return [{ place, lim, sizes, step: 0 }]; // step = which of the three sizes it uses now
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
  let cols = columns(); // first try: everything medium
  while (total(cols) > m.maxW) {
    // Too wide: make one tile smaller. The least shrunk first, then the widest, then the last one.
    const next = items.filter((i) => i.step < 2).reverse().sort((a, b) => a.step - b.step || size(b).w - size(a).w)[0];
    if (!next) return false; // everything is already at its smallest: give up
    next.step++; // one size smaller
    cols = columns(); // pack again
  }
  let x = 0; // the left edge of the next column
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
