// home.ts: the Home tab. It is a grid of widget tiles: always 2 rows, and as many columns as the widgets need (at least 4 = the normal open island, at most 8). When a widget is put further right, the island glides WIDER; when the right-most widget goes away, it glides back. Which widget sits where, and how big it is (small, medium or big), is the LAYOUT (layout.ts), saved in the browser storage. Every widget lives in its own file in this folder; a new widget = one new line in WIDGETS below. The look is in home.css.
// EDIT MODE (Droppy style): the "Edit" button (top right) turns it on. Then the pill "Live Widgets" shows top left, every tile gets a dashed outline and a red minus, and the SHELF takes the place of the dock under the island: one round icon per widget (a blue check on the ones already on Home), a round X (throw the changes away) and a round check (save). Tapping a shelf icon puts that widget at the right end of the grid and the island glides wider. A tile can be dragged to a free spot. NOTHING is saved until the check is pressed.

// Bring in the Tab type (what a tab must have) from the tab system.
import type { Tab } from "../tabs/tabs";
// Bring in the Widget type (what a widget must have), the size names (to try big to small) and the helper that finds one size of a widget.
import { sizeOf, type SizeId, type Widget } from "./widgets";
// Bring in the widgets.
import { clockAnalogWidget, clockDigitalWidget } from "./clock";
import { dateWidget } from "./date";
import { calendarWidget } from "./calendar";
// Bring in the layout tools: the grid limits, the "does it fit here" check, the used-columns count, loading and saving, and the Placement type.
import { MAX_COLS, MIN_COLS, ROWS, canPlace, loadLayout, saveLayout, usedColumns, type Placement } from "./layout";
// Bring in the island state (which tab is chosen), the function that makes the open island wider, and the settings reader.
import { state } from "../state";
import { setOpenExtraWidth } from "../notch";
import { getSetting, onSettingChange } from "../settingsStore";

// Every widget that exists, in the order they are shown on the shelf.
const WIDGETS: Widget[] = [clockAnalogWidget, clockDigitalWidget, dateWidget, calendarWidget];

// The space between two tiles, in pixels. It must be the same number as "gap" in home.css.
const GAP = 10;
// The space the tab page leaves left and right of the grid, in pixels (22 on each side, see tabs.css).
const SIDE_PADDING = 44;

// The small red circle with a white minus (the remove button on a tile in edit mode). Drawn as SVG, so its edge is smooth.
const MINUS_ICON = `<svg viewBox="0 0 18 18" aria-hidden="true"><circle cx="9" cy="9" r="9" fill="#ff453a"/><path d="M5 9h8" stroke="#fff" stroke-width="2" stroke-linecap="round"/></svg>`;
// The small white X (cancel button on the shelf) and the small white check (save button on the shelf), also SVG.
const CANCEL_ICON = `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M6 6l8 8M14 6l-8 8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>`;
const SAVE_ICON = `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M5 10.5l3.4 3.4L15 7" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
// The tiny blue check on a shelf icon whose widget is already on Home.
const BADGE_ICON = `<svg viewBox="0 0 12 12" aria-hidden="true"><circle cx="6" cy="6" r="6" fill="#0a84ff"/><path d="M3.3 6.2l1.8 1.8 3.6-3.8" fill="none" stroke="#fff" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
// The picture on the round shelf icon of each widget (20 x 20 outline pictures; "currentColor" = the text colour). A widget that has no entry here gets the first letter of its name.
const SHELF_ICONS: Record<string, string> = {
  // A ring with two hands.
  "clock-analog": `<svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="7" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M10 6v4l2.6 1.6" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>`,
  // A rounded box with two dots (the colon of 12:30).
  "clock-digital": `<svg viewBox="0 0 20 20" aria-hidden="true"><rect x="2.5" y="5.5" width="15" height="9" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.6"/><circle cx="10" cy="8.6" r="0.9" fill="currentColor"/><circle cx="10" cy="11.4" r="0.9" fill="currentColor"/></svg>`,
  // A calendar sheet with a bar on top and one day marked.
  date: `<svg viewBox="0 0 20 20" aria-hidden="true"><rect x="3.5" y="4.5" width="13" height="12" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M3.5 8.2h13" stroke="currentColor" stroke-width="1.6"/><circle cx="10" cy="12.4" r="1.4" fill="currentColor"/></svg>`,
  // A calendar sheet with a grid of dots.
  calendar: `<svg viewBox="0 0 20 20" aria-hidden="true"><rect x="3.5" y="4.5" width="13" height="12" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M3.5 8.2h13" stroke="currentColor" stroke-width="1.6"/><g fill="currentColor"><circle cx="7" cy="11" r="0.9"/><circle cx="10" cy="11" r="0.9"/><circle cx="13" cy="11" r="0.9"/><circle cx="7" cy="13.8" r="0.9"/><circle cx="10" cy="13.8" r="0.9"/></g></svg>`,
};

// ---- State ----
// The boxes of the widgets. A widget is built ONE time, when it is first placed, and the box is kept (so removing and adding a widget again never builds it twice).
const boxes = new Map<string, HTMLElement>();
// Where each widget sits now, and in which size (filled in build()).
let layout: Placement[] = [];
// The layout as it was when edit mode started (null = not editing). The X button and leaving Home put this back; the check button saves the new layout instead.
let snapshot: Placement[] | null = null;
// True while the Home tab is on screen (the island is open AND Home is chosen).
let homeOn = false;
// True while edit mode is on (dashed cells, drag, red minus, the shelf in the dock's place).
let editing = false;

// ---- The page parts (found once, in build()) ----
// The whole page (tabs.ts adds the class "tab-view" to it). It carries data-attributes that home.css reads.
let page: HTMLElement;
// The layer with the dashed cells (and the ghost), behind the tiles.
let cellsLayer: HTMLElement;
// The grid element that holds the tiles.
let grid: HTMLElement;
// The Edit button at the top right (it hides while editing, because the shelf has the X and the check then).
let editButton: HTMLElement;
// The shelf: a box that is put INTO the dock the first time edit mode starts (null until then). The dock's glass, its place under the island and its click-through already work, so the shelf only has to fill it.
let shelf: HTMLElement | null = null;
// The "ghost": a see-through box that shows where a widget would land (while dragging).
const ghost = document.createElement("div");

// Find one element inside the page by its CSS selector. If it is missing the page was built wrong, so say so clearly.
function find<T extends Element>(selector: string): T {
  // Ask the page for it.
  const element = page.querySelector<T>(selector);
  // Not there: a mistake in the page text, stop with a clear message.
  if (!element) throw new Error(`home.ts: ${selector} is missing in the page`);
  // Give it back.
  return element;
}

// Give the box of a widget, building it first if this is the first time.
function boxFor(widget: Widget): HTMLElement {
  // Already built: use it.
  const old = boxes.get(widget.id);
  if (old) return old;
  // Not yet: build it and keep it.
  const box = widget.build();
  boxes.set(widget.id, box);
  return box;
}

// Find a widget by its id (undefined when there is none).
function widgetById(id: string): Widget | undefined {
  // Look in the list of all widgets.
  return WIDGETS.find((w) => w.id === id);
}

// How many columns Home shows right now: the columns the placed widgets use, never fewer than MIN_COLS and never more than MAX_COLS.
function viewCols(): number {
  // Keep the used columns between the smallest and the biggest grid.
  return Math.min(MAX_COLS, Math.max(MIN_COLS, usedColumns(layout, WIDGETS)));
}

// Can this widget (in this size) be put with its top-left corner at (col, row) AND lie completely inside the columns that are on screen now? (Used while dragging: a drop can only reach what is visible.)
function canPlaceHere(id: string, size: SizeId, col: number, row: number): boolean {
  // The widget, to know how many columns this size covers.
  const widget = widgetById(id);
  if (!widget) return false;
  // Inside the visible columns, and free.
  return col + sizeOf(widget, size).cols <= viewCols() && canPlace(layout, WIDGETS, id, size, col, row);
}

// Make the island as wide as the columns need. The extra width is how many columns beyond the normal four are shown, times the width of one column plus its gap. Only the Home tab being CHOSEN counts (not "on screen"), so the island already has the right width when it opens; any other tab chosen = back to the normal width.
function applyWidth(cols: number): void {
  // Tell home.css how many columns the grid has.
  page.style.setProperty("--home-cols", String(cols));
  // The width of one column at the normal island size: the open width, minus the page padding and the three gaps, divided by the four columns.
  const cell = (Number(getSetting("openWidth")) - SIDE_PADDING - 3 * GAP) / MIN_COLS;
  // Each extra column adds one cell and one gap. Rounded to whole pixels, so the island's edge never lands between two screen dots.
  const extra = state.tab === "home" ? Math.round((cols - MIN_COLS) * (cell + GAP)) : 0;
  // Ask the island for this extra width (it glides there).
  setOpenExtraWidth(Math.max(0, extra));
}

// Show the ghost box over the cells where the widget would land when its top-left corner is at (col, row).
function showGhost(widget: Widget, size: SizeId, col: number, row: number): void {
  // How many columns and rows this size covers.
  const { cols, rows } = sizeOf(widget, size);
  // Same placing rule as the tiles: start at this line and cover N columns / rows.
  ghost.style.gridColumn = `${col + 1} / span ${cols}`;
  ghost.style.gridRow = `${row + 1} / span ${rows}`;
  // Make it visible.
  ghost.hidden = false;
}

// Put a widget from the shelf on Home: at the RIGHT END of the grid (right behind the widgets that are there). It tries the medium size first, then the small one, then the big one. When there is no room at the right end (the grid is full to the right) it takes the first free spot anywhere. When nothing fits, the shelf icon shakes. Nothing is saved here (the check button saves).
function addFromShelf(widget: Widget, icon: HTMLElement): void {
  // Already on Home: nothing to add.
  if (layout.some((p) => p.id === widget.id)) return;
  // The first free column at the right end.
  const rightEnd = usedColumns(layout, WIDGETS);
  // The sizes to try, in this order.
  const order: SizeId[] = ["medium", "small", "big"];
  // First pass: the right end (top row, then bottom row). Second pass: any free cell, left to right.
  for (const anywhere of [false, true]) {
    for (const size of order) {
      // Go through the cells that this pass allows.
      for (let col = anywhere ? 0 : rightEnd; col < MAX_COLS; col++) {
        for (let row = 0; row < ROWS; row++) {
          // A free spot: put it there, draw again (the island glides wider if needed) and stop.
          if (canPlace(layout, WIDGETS, widget.id, size, col, row)) {
            layout.push({ id: widget.id, col, row, size });
            render();
            return;
          }
        }
      }
    }
  }
  // No room at all: a short shake on the shelf icon says "no". The class is taken off when the shake is over.
  icon.classList.add("home-nope");
  icon.addEventListener("animationend", () => icon.classList.remove("home-nope"), { once: true });
}

// Remove the widget with this id from Home (its box is kept, in case it is added again). Not saved until the check.
function removeWidget(id: string): void {
  // Keep every placement except this one.
  layout = layout.filter((p) => p.id !== id);
  // Draw again (render also tells the widget it is no longer on screen, and the island may get narrower).
  render();
}

// Start edit mode: remember the layout as it is now (a copy, so later changes cannot touch it).
function startEditing(): void {
  // Copy every placement.
  snapshot = layout.map((p) => ({ ...p }));
  editing = true;
  render();
}

// End edit mode. With save = true the new layout is kept (and stored); with save = false the old layout comes back.
function stopEditing(save: boolean): void {
  // Not editing: nothing to end.
  if (!editing) return;
  // Save the new layout, or go back to the copy made at the start.
  if (save) saveLayout(layout);
  else if (snapshot) layout = snapshot;
  // Edit mode is over; the copy is not needed any more.
  snapshot = null;
  editing = false;
  render();
}

// Start dragging a tile. The tile follows the pointer; the ghost shows the spot it would land on; when the pointer is released on a free spot the widget moves there, otherwise it jumps back.
function startDrag(down: PointerEvent, place: Placement, widget: Widget, tile: HTMLElement): void {
  // Only the main (left) button drags.
  if (down.button !== 0) return;
  // The grid's size on screen, the number of columns it has now, and the distance from one cell to the next (a cell plus a gap).
  const rect = grid.getBoundingClientRect();
  const cols = viewCols();
  const strideX = (rect.width + GAP) / cols;
  const strideY = (rect.height + GAP) / ROWS;
  // Which cell a screen position is over (can be outside the grid: then the placing check says no).
  const cellAt = (x: number, y: number) => ({ col: Math.floor((x - rect.left) / strideX), row: Math.floor((y - rect.top) / strideY) });
  // Which cell of the tile was grabbed, as a distance from the tile's top-left cell (so a tile grabbed in its lower right keeps that grip).
  const grab = cellAt(down.clientX, down.clientY);
  const gripCol = grab.col - place.col;
  const gripRow = grab.row - place.row;
  // The spot the widget would land on now (null = the pointer is over a place where it does not fit).
  let target: { col: number; row: number } | null = null;
  // Keep getting the pointer's events on this tile, even when the pointer leaves it.
  tile.setPointerCapture(down.pointerId);
  // The tile looks "lifted" (home.css).
  tile.classList.add("dragging");
  // While the pointer moves: slide the tile with it and update the ghost.
  const onMove = (move: PointerEvent): void => {
    // Move the tile by how far the pointer travelled since the press.
    tile.style.transform = `translate(${move.clientX - down.clientX}px, ${move.clientY - down.clientY}px)`;
    // The cell under the pointer, and from it the cell where the tile's top-left corner would be.
    const here = cellAt(move.clientX, move.clientY);
    const col = here.col - gripCol;
    const row = here.row - gripRow;
    // Fits: remember it and show the ghost. Does not fit: forget it and hide the ghost.
    if (canPlaceHere(widget.id, place.size, col, row)) {
      target = { col, row };
      showGhost(widget, place.size, col, row);
    } else {
      target = null;
      ghost.hidden = true;
    }
  };
  // When the drag ends (released or cancelled): stop listening, move the widget if it may, draw again.
  const finish = (cancelled: boolean): void => {
    // Stop listening to this drag.
    tile.removeEventListener("pointermove", onMove);
    tile.removeEventListener("pointerup", onUp);
    tile.removeEventListener("pointercancel", onCancel);
    // Hide the ghost.
    ghost.hidden = true;
    // Moved to a free spot that is different from the old one: store the new place (saved only with the check button).
    if (!cancelled && target && (target.col !== place.col || target.row !== place.row)) {
      place.col = target.col;
      place.row = target.row;
    }
    // Draw everything again: the tile appears at its place (new or old) and the temporary movement is gone.
    render();
  };
  // The two ways a drag ends.
  const onUp = (): void => finish(false);
  const onCancel = (): void => finish(true);
  // Start listening.
  tile.addEventListener("pointermove", onMove);
  tile.addEventListener("pointerup", onUp);
  tile.addEventListener("pointercancel", onCancel);
}

// Start resizing a tile by its right edge. While the pointer moves left / right, the tile takes the size (of its own three) whose width in columns is closest to where the pointer is, as long as that size fits at its place (or, failing that, in the top row). The island grows or shrinks with it, because every change draws again. Nothing is saved here (the check button saves).
function startResize(down: PointerEvent, place: Placement, widget: Widget): void {
  // Only the main (left) button resizes.
  if (down.button !== 0) return;
  // Do not let the press start the text selection or a tile drag.
  down.preventDefault();
  // While the pointer moves: find the wanted width in columns and switch to the closest size that fits.
  const onMove = (move: PointerEvent): void => {
    // The grid's place on screen RIGHT NOW (the island may still be gliding, so it is measured again every time) and the distance from one column to the next (a column plus a gap).
    const rect = grid.getBoundingClientRect();
    const strideX = (rect.width + GAP) / viewCols();
    // The column line the pointer is nearest to, minus the tile's first column = the wanted width in columns (at least 1).
    const wanted = Math.max(1, Math.round((move.clientX - rect.left + GAP) / strideX) - place.col);
    // Walk through the widget's sizes and keep the one whose width is closest to the wanted width (the first one wins a tie) and that fits: first at the tile's own row, otherwise in the top row.
    let best: { size: SizeId; row: number; gap: number } | null = null;
    for (const option of widget.sizes) {
      // How far this size's width is from the wanted width.
      const gap = Math.abs(option.cols - wanted);
      // Not better than the one we already have: skip.
      if (best && gap >= best.gap) continue;
      // Does it fit at the tile's row? Otherwise try the top row.
      const row = canPlace(layout, WIDGETS, widget.id, option.id, place.col, place.row) ? place.row : canPlace(layout, WIDGETS, widget.id, option.id, place.col, 0) ? 0 : -1;
      // It fits somewhere: it is the best so far.
      if (row >= 0) best = { size: option.id, row, gap };
    }
    // A different size than now: store it and draw again (the island glides to the new width).
    if (best && (best.size !== place.size || best.row !== place.row)) {
      place.size = best.size;
      place.row = best.row;
      render();
    }
  };
  // The pointer is released or the press is cancelled: stop listening.
  const onEnd = (): void => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onEnd);
    window.removeEventListener("pointercancel", onEnd);
  };
  // The tiles are rebuilt on every change, so the listeners sit on the window (they live on while the tile under the pointer is replaced).
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onEnd);
  window.addEventListener("pointercancel", onEnd);
}

// Draw the dashed cells (and the ghost): ROWS rows and as many columns as are on screen. A cell that lies under a tile draws no line, because the tile has its own dashed outline.
function renderCells(cols: number): void {
  // The new cells, collected here and put into the layer in one go.
  const nodes: HTMLElement[] = [];
  // Which cells are covered by a tile (written as "col,row").
  const used = new Set<string>();
  for (const place of layout) {
    // The widget's size tells how many cells it covers.
    const widget = widgetById(place.id);
    if (!widget) continue;
    const size = sizeOf(widget, place.size);
    // Mark every cell inside its rectangle.
    for (let r = 0; r < size.rows; r++) for (let c = 0; c < size.cols; c++) used.add(`${place.col + c},${place.row + r}`);
  }
  // Walk through all cells, row by row.
  for (let row = 0; row < ROWS; row++) {
    for (let col = 0; col < cols; col++) {
      // One cell box.
      const cell = document.createElement("div");
      // Its class, so home.css can draw it dashed.
      cell.className = "home-cell";
      // Its place in the grid (lines count from 1).
      cell.style.gridColumn = String(col + 1);
      cell.style.gridRow = String(row + 1);
      // home.css hides the dashed line of a cell that lies under a tile.
      cell.dataset.used = used.has(`${col},${row}`) ? "true" : "false";
      // Collect the cell.
      nodes.push(cell);
    }
  }
  // Put the cells and the ghost (last, so it is drawn on top) into the layer. The ghost starts hidden.
  ghost.hidden = true;
  cellsLayer.replaceChildren(...nodes, ghost);
}

// Put the shelf into the dock (the first time it is needed) and fill it: one round icon per widget, then the X and the check.
function renderShelf(): void {
  // Not editing: nothing to draw (home.css hides the shelf and shows the dock again).
  if (!editing) return;
  // First time: make the shelf box and put it into the dock. A press on the shelf must not reach the dock's own press code (it would start the glass lens), so pointerdown stops here.
  if (!shelf) {
    const dock = document.getElementById("dock");
    // No dock in this page (should not happen): nothing to do.
    if (!dock) return;
    shelf = document.createElement("div");
    shelf.id = "home-shelf";
    shelf.addEventListener("pointerdown", (e) => e.stopPropagation());
    // One listener for all shelf buttons: it looks at which button was pressed.
    shelf.addEventListener("click", onShelfClick);
    dock.appendChild(shelf);
  }
  // One round icon per widget: its picture, its name under it, and the blue check badge when it is already on Home.
  const items = WIDGETS.map((w) => {
    // Already on Home?
    const placed = layout.some((p) => p.id === w.id);
    // The picture (or the first letter when the widget has none).
    const picture = SHELF_ICONS[w.id] ?? `<b>${w.label.charAt(0)}</b>`;
    // The button: round icon, optional badge, name.
    return `<button type="button" class="shelf-item" data-widget="${w.id}" data-placed="${placed}" title="${w.label}"><span class="shelf-icon">${picture}</span>${placed ? `<span class="shelf-badge">${BADGE_ICON}</span>` : ""}<span class="shelf-name">${w.label}</span></button>`;
  }).join("");
  // The shelf: the icons (they scroll sideways when there are many), then the X and the check.
  shelf.innerHTML = `<div class="shelf-items">${items}</div><div class="shelf-end"><button type="button" class="shelf-round" data-act="cancel" aria-label="Cancel and throw the changes away">${CANCEL_ICON}</button><button type="button" class="shelf-round" data-act="save" data-primary="true" aria-label="Save the changes">${SAVE_ICON}</button></div>`;
}

// A click somewhere on the shelf: the X, the check, or a widget icon.
function onShelfClick(event: Event): void {
  // The button that was pressed (the picture inside can be the click target, so look for the button around it).
  const button = (event.target as Element).closest<HTMLElement>("button");
  if (!button) return;
  // X = back to the old layout, check = keep the new one.
  if (button.dataset.act === "cancel") return stopEditing(false);
  if (button.dataset.act === "save") return stopEditing(true);
  // A widget icon: add that widget (it shakes when there is no room).
  const widget = widgetById(button.dataset.widget ?? "");
  if (widget) addFromShelf(widget, button);
}

// Draw everything: the tiles, the cells, the shelf, and the width of the island. Also tell every widget whether it is on screen now.
function render(): void {
  // How many columns are on screen now.
  const cols = viewCols();
  // The grid gets that many columns and the island gets the width for them.
  applyWidth(cols);
  // The new tiles, collected here and put into the grid in one go.
  const tiles: HTMLElement[] = [];
  // Walk through the placed widgets.
  for (const place of layout) {
    // The widget with this id (a widget that no longer exists is skipped).
    const widget = widgetById(place.id);
    if (!widget) continue;
    // Its size in cells.
    const size = sizeOf(widget, place.size);
    // The tile.
    const tile = document.createElement("div");
    // Its class, so home.css can style it.
    tile.className = "home-tile";
    // The widget's id as a data-attribute (handy for the CSS and for tests).
    tile.dataset.widget = widget.id;
    // The size name (small, medium or big) as a data-attribute.
    tile.dataset.size = size.id;
    // Where the tile sits: "start / span N" = begin at this line and cover N columns / rows (grid lines count from 1).
    tile.style.gridColumn = `${place.col + 1} / span ${size.cols}`;
    tile.style.gridRow = `${place.row + 1} / span ${size.rows}`;
    // Put the widget's own box into the tile, and tell the box its size name (the widget's CSS reads it to change its look).
    const box = boxFor(widget);
    box.dataset.size = size.id;
    tile.appendChild(box);
    // In edit mode the tile gets a remove button and can be dragged.
    if (editing) {
      // The red minus button.
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "home-remove";
      remove.setAttribute("aria-label", `Remove ${widget.label}`);
      remove.innerHTML = MINUS_ICON;
      // A click removes the widget. (stopPropagation on pointerdown: the press must not also start a drag.)
      remove.addEventListener("click", () => removeWidget(widget.id));
      remove.addEventListener("pointerdown", (e) => e.stopPropagation());
      tile.appendChild(remove);
      // The resize handle: a thin strip along the right edge. Pressing it starts a resize (stopPropagation: the press must not also start a tile drag).
      const handle = document.createElement("div");
      handle.className = "home-resize";
      handle.addEventListener("pointerdown", (e) => {
        e.stopPropagation();
        startResize(e, place, widget);
      });
      tile.appendChild(handle);
      // Pressing anywhere else on the tile starts a drag.
      tile.addEventListener("pointerdown", (e) => startDrag(e, place, widget, tile));
    }
    // Collect the tile.
    tiles.push(tile);
  }
  // Replace everything in the grid with the new tiles.
  grid.replaceChildren(...tiles);
  // Tell home.css what is going on: the edit look (dashed cells, "Live Widgets" pill) is on while editing.
  page.dataset.edit = editing ? "on" : "off";
  // A click inside the page must not close the island while editing (tabs.ts looks for this attribute).
  page.toggleAttribute("data-keep-open", editing);
  // The Edit button only shows when not editing.
  editButton.hidden = editing;
  // Tell the whole page (home.css and clickthrough.ts read it) whether the shelf has taken the dock's place. Only while Home is really on screen.
  const shelfOn = editing && homeOn;
  const root = document.documentElement;
  // Only touch the page when the value really changes, so the click-through watcher is woken exactly once per change.
  if ((root.dataset.homeEdit === "on") !== shelfOn) {
    root.dataset.homeEdit = shelfOn ? "on" : "off";
    // The dock changed its size and content: tell clickthrough.ts to look at the dock's box again.
    window.dispatchEvent(new Event("notch-reshaped"));
  }
  // The cells and the shelf.
  renderCells(cols);
  renderShelf();
  // Tell every built widget: on screen (Home is on and it is placed) or not.
  for (const widget of WIDGETS) {
    // A widget that was never built has nothing running, so it is skipped.
    if (!boxes.has(widget.id)) continue;
    // True only when Home is on screen AND this widget has a place.
    widget.setActive?.(homeOn && layout.some((p) => p.id === widget.id));
  }
}

// The Home tab: its id, its name, its icon (a house, on a 20 x 20 grid) and the functions that build and run its page.
export const homeTab: Tab = {
  // The name for the code.
  id: "home",
  // The name people read.
  label: "Home",
  // The icon: a house outline. "currentColor" means "use the text colour", so the dock can make it white or blue.
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3.5 9.2 10 3.6l6.5 5.6V16a.9.9 0 0 1-.9.9H12v-4.4H8v4.4H4.4a.9.9 0 0 1-.9-.9z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/></svg>`,
  // Builds the page once, at start.
  build: () => {
    // The page box.
    page = document.createElement("div");
    // Its class, so home.css can style it.
    page.className = "home";
    // The parts: a stage (a box the other layers are laid over exactly) holding the dashed cells (behind) and the tile grid, the "Live Widgets" pill at the top left (only visible while editing), and the Edit button at the top right.
    page.innerHTML = `
      <div class="home-stage">
        <div class="home-cells"></div>
        <div class="home-grid"></div>
      </div>
      <div class="home-title">Live Widgets</div>
      <div class="home-bar">
        <button type="button" class="home-btn" data-act="edit">Edit</button>
      </div>`;
    // Find the parts and remember them.
    cellsLayer = find(".home-cells");
    grid = find(".home-grid");
    editButton = find('[data-act="edit"]');
    // The ghost's class (it is put into the cells layer by renderCells).
    ghost.className = "home-ghost";
    // The Edit button starts edit mode.
    editButton.addEventListener("click", startEditing);
    // The open width setting decides how wide one column is, so when it changes the island width must be worked out again.
    onSettingChange((id) => {
      if (id === "openWidth") render();
    });
    // Load the saved layout (or the default one) and draw it.
    layout = loadLayout(WIDGETS);
    render();
    // Give the page back to tabs.ts.
    return page;
  },
  // Called by tabs.ts: true = Home is on screen, false = it is not. When it goes away, edit mode ends and the changes are thrown away (so edit mode never stays on by accident, and a half-done edit is never saved without the check).
  setActive: (on) => {
    // Remember it.
    homeOn = on;
    // Not built yet: nothing to update.
    if (!grid) return;
    // Leaving Home (or closing the island) while editing: back to the saved layout.
    if (!on && editing) {
      if (snapshot) layout = snapshot;
      snapshot = null;
      editing = false;
    }
    // Draw again, which also tells the widgets and gives the island the right width (the normal width when another tab is chosen).
    render();
  },
};
