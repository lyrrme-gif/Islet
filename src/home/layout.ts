// layout.ts: WHERE each widget sits on the Home grid, how big it is, and the rules for placing one. The layout is saved in the browser storage, so it is the same next start.

// Bring in the widget types: the Widget itself, the size names and the helper that finds one size of a widget.
import { SIZE_IDS, sizeOf, type SizeId, type Widget } from "./widgets";

// The Home grid always has 2 rows. The number of columns is NOT fixed: Home shows at least MIN_COLS (the normal open island) and grows column by column, up to MAX_COLS, when widgets are put further right.
export const ROWS = 2;
export const MIN_COLS = 4;
export const MAX_COLS = 8;

// One placed widget: which widget, the cell of its top-left corner (col 0 to 7, row 0 to 1) and which of its three sizes it has.
export type Placement = { id: string; col: number; row: number; size: SizeId };

// The name under which the layout is saved in the browser storage.
const KEY = "lyrrs-notch-home-layout";

// Can the widget with this id and this size be put with its top-left corner at (col, row)? It must fit inside the biggest possible grid (MAX_COLS x ROWS) and must not cover another placed widget. The widget's own old place is ignored (so a move or a resize may overlap where it is now).
export function canPlace(list: Placement[], catalog: Widget[], id: string, size: SizeId, col: number, row: number): boolean {
  // Find the widget to get its size. An unknown id cannot be placed.
  const widget = catalog.find((w) => w.id === id);
  if (!widget) return false;
  // How many columns and rows this size covers.
  const { cols, rows } = sizeOf(widget, size);
  // Outside the grid: no.
  if (col < 0 || row < 0 || col + cols > MAX_COLS || row + rows > ROWS) return false;
  // Check every other placed widget for overlap.
  for (const other of list) {
    // Not against itself.
    if (other.id === id) continue;
    // The other widget's size (a widget that no longer exists is ignored).
    const otherWidget = catalog.find((w) => w.id === other.id);
    if (!otherWidget) continue;
    const otherSize = sizeOf(otherWidget, other.size);
    // Two rectangles overlap when each starts before the other one ends, both sideways and up-down.
    const overlap = col < other.col + otherSize.cols && other.col < col + cols && row < other.row + otherSize.rows && other.row < row + rows;
    // Overlap: this spot is taken.
    if (overlap) return false;
  }
  // Fits and is free.
  return true;
}

// How many columns the placed widgets use (the right edge of the rightmost one). 0 when nothing is placed.
export function usedColumns(list: Placement[], catalog: Widget[]): number {
  // Start with nothing used.
  let used = 0;
  for (const place of list) {
    // A widget that no longer exists is ignored.
    const widget = catalog.find((w) => w.id === place.id);
    if (!widget) continue;
    // Its right edge is its first column plus its width; keep the biggest one.
    used = Math.max(used, place.col + sizeOf(widget, place.size).cols);
  }
  return used;
}

// The layout used the first time (and when the saved one is broken): the analog clock on the left, the digital clock and the date on the right (all medium).
export function defaultLayout(): Placement[] {
  return [
    { id: "clock-analog", col: 0, row: 0, size: "medium" },
    { id: "clock-digital", col: 2, row: 0, size: "medium" },
    { id: "date", col: 2, row: 1, size: "medium" },
  ];
}

// Read the saved layout. Nothing saved or unreadable = the default. A saved list is checked widget by widget (known id, no duplicate, fits, no overlap) and bad entries are dropped, so a broken file can never break Home. An entry from the old version (no size) becomes "medium", the size it had then. An empty saved list is allowed (the user removed everything).
export function loadLayout(catalog: Widget[]): Placement[] {
  try {
    // The saved text, if any.
    const text = localStorage.getItem(KEY);
    // Nothing saved yet: the default.
    if (text === null) return defaultLayout();
    // Turn the text back into data.
    const data: unknown = JSON.parse(text);
    // Not a list: the default.
    if (!Array.isArray(data)) return defaultLayout();
    // Build the good list one entry at a time.
    const good: Placement[] = [];
    for (const item of data) {
      // Each entry must be an object with an id and two whole numbers (the size is optional).
      const p = item as Partial<Placement> | null;
      if (!p || typeof p.id !== "string" || !Number.isInteger(p.col) || !Number.isInteger(p.row)) continue;
      // The size: a known name, otherwise medium.
      const size: SizeId = SIZE_IDS.includes(p.size as SizeId) ? (p.size as SizeId) : "medium";
      // A widget may only be placed once.
      if (good.some((g) => g.id === p.id)) continue;
      // Only keep it when it fits next to the ones already kept.
      if (canPlace(good, catalog, p.id, size, p.col as number, p.row as number)) good.push({ id: p.id, col: p.col as number, row: p.row as number, size });
    }
    // The checked list.
    return good;
  } catch {
    // Storage blocked or the text is broken: the default.
    return defaultLayout();
  }
}

// Save the layout. A failure (storage full or blocked) is ignored: the layout still works for this run.
export function saveLayout(list: Placement[]): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    // Nothing to do.
  }
}
