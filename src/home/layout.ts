// layout.ts: WHERE each widget sits on the Home grid, and the rules for placing one. The layout is saved in the browser storage, so it is the same next start.

// Bring in the Widget type (a widget knows its size in grid cells).
import type { Widget } from "./widgets";

// The Home grid: 4 columns and 2 rows of cells.
export const COLS = 4;
export const ROWS = 2;

// One placed widget: which widget, and the cell of its top-left corner (col 0 to 3, row 0 to 1).
export type Placement = { id: string; col: number; row: number };

// The name under which the layout is saved in the browser storage.
const KEY = "lyrrs-notch-home-layout";

// Can the widget with this id be put with its top-left corner at (col, row)? It must fit inside the grid and must not cover another placed widget. The widget's own old place is ignored (so a move may overlap where it is now).
export function canPlace(list: Placement[], catalog: Widget[], id: string, col: number, row: number): boolean {
  // Find the widget to get its size. An unknown id cannot be placed.
  const widget = catalog.find((w) => w.id === id);
  if (!widget) return false;
  // Outside the grid: no.
  if (col < 0 || row < 0 || col + widget.cols > COLS || row + widget.rows > ROWS) return false;
  // Check every other placed widget for overlap.
  for (const other of list) {
    // Not against itself.
    if (other.id === id) continue;
    // The other widget's size (a widget that no longer exists is ignored).
    const size = catalog.find((w) => w.id === other.id);
    if (!size) continue;
    // Two rectangles overlap when each starts before the other one ends, both sideways and up-down.
    const overlap = col < other.col + size.cols && other.col < col + widget.cols && row < other.row + size.rows && other.row < row + widget.rows;
    // Overlap: this spot is taken.
    if (overlap) return false;
  }
  // Fits and is free.
  return true;
}

// The layout used the first time (and when the saved one is broken): the analog clock on the left, the digital clock and the date on the right.
export function defaultLayout(): Placement[] {
  return [
    { id: "clock-analog", col: 0, row: 0 },
    { id: "clock-digital", col: 2, row: 0 },
    { id: "date", col: 2, row: 1 },
  ];
}

// Read the saved layout. Nothing saved or unreadable = the default. A saved list is checked widget by widget (known id, no duplicate, fits, no overlap) and bad entries are dropped, so a broken file can never break Home. An empty saved list is allowed (the user removed everything).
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
      // Each entry must be an object with an id and two whole numbers.
      const p = item as Partial<Placement> | null;
      if (!p || typeof p.id !== "string" || !Number.isInteger(p.col) || !Number.isInteger(p.row)) continue;
      // Only keep it when it fits next to the ones already kept.
      if (canPlace(good, catalog, p.id, p.col as number, p.row as number)) good.push({ id: p.id, col: p.col as number, row: p.row as number });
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
