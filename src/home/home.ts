// home.ts: the Home tab. It is a grid of widget tiles: always 2 rows, and as many columns as the widgets need (at least 4 = the normal open island, at most 8). When a widget is put further right, the island glides WIDER; when the right-most widget goes away, it glides back. Which widget sits where, and how big it is (small, medium or big), is the LAYOUT (layout.ts), saved in the browser storage. Every widget lives in its own file in this folder; a new widget = one new line in WIDGETS below. The look is in home.css.
// EDIT MODE: the "Edit" button (top right) turns it on. Then "+ Add widget" appears next to it, the empty cells show as dashed boxes, a tile can be dragged to a free spot, a red minus on a tile removes it and a small letter button (S / M / B) on a tile changes its size. "+ Add widget" opens a list of the widgets that are not on Home, each with a Small / Medium / Big choice; picking one highlights the free spots where it fits (the island widens to show room at the right), and clicking a spot places it.

// Bring in the Tab type (what a tab must have) from the tab system.
import type { Tab } from "../tabs/tabs";
// Bring in the Widget type (what a widget must have), the size names and the helper that finds one size of a widget.
import { SIZE_IDS, SIZE_LABELS, sizeOf, type SizeId, type Widget } from "./widgets";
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

// Every widget that exists, in the order they are listed in the "Add widget" list.
const WIDGETS: Widget[] = [clockAnalogWidget, clockDigitalWidget, dateWidget, calendarWidget];

// The space between two tiles, in pixels. It must be the same number as "gap" in home.css.
const GAP = 10;
// The space the tab page leaves left and right of the grid, in pixels (22 on each side, see tabs.css).
const SIDE_PADDING = 44;

// The small red circle with a white minus (the remove button on a tile in edit mode). Drawn as SVG, so its edge is smooth.
const MINUS_ICON = `<svg viewBox="0 0 18 18" aria-hidden="true"><circle cx="9" cy="9" r="9" fill="#ff453a"/><path d="M5 9h8" stroke="#fff" stroke-width="2" stroke-linecap="round"/></svg>`;

// ---- State ----
// The boxes of the widgets. A widget is built ONE time, when it is first placed, and the box is kept (so removing and adding a widget again never builds it twice).
const boxes = new Map<string, HTMLElement>();
// Where each widget sits now, and in which size (filled in build()).
let layout: Placement[] = [];
// True while the Home tab is on screen (the island is open AND Home is chosen).
let homeOn = false;
// True while edit mode is on (dashed cells, drag, red minus, size buttons, the Add button).
let editing = false;
// The widget and size the user picked in the list and now wants to place (null = none).
let adding: { id: string; size: SizeId } | null = null;
// True while the "Add widget" list is open.
let pickerOpen = false;

// ---- The page parts (found once, in build()) ----
// The whole page (tabs.ts adds the class "tab-view" to it). It carries data-attributes that home.css reads.
let page: HTMLElement;
// The layer with the dashed cells (and the ghost), behind the tiles.
let cellsLayer: HTMLElement;
// The grid element that holds the tiles.
let grid: HTMLElement;
// The list of widgets that can be added.
let picker: HTMLElement;
// The two buttons at the top right.
let addButton: HTMLElement;
let editButton: HTMLElement;
// The "ghost": a see-through box that shows where a widget would land (while adding or dragging).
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

// How many columns Home shows right now: the columns the placed widgets use, plus (while a widget is being added) room for the widget that is coming, never fewer than MIN_COLS and never more than MAX_COLS.
function viewCols(): number {
  // The columns the placed widgets need.
  let wanted = usedColumns(layout, WIDGETS);
  // A widget is being added: leave room for it at the right.
  if (adding) {
    // The widget being added (if it still exists).
    const widget = widgetById(adding.id);
    if (widget) wanted += sizeOf(widget, adding.size).cols;
  }
  // Keep it between the smallest and the biggest grid.
  return Math.min(MAX_COLS, Math.max(MIN_COLS, wanted));
}

// Can this widget (in this size) be put with its top-left corner at (col, row) AND lie completely inside the columns that are on screen now? (The plain rule in layout.ts allows the whole 8-column grid, but a click or a drop can only reach what is visible.)
function canPlaceHere(id: string, size: SizeId, col: number, row: number): boolean {
  // The widget, to know how many columns this size covers.
  const widget = widgetById(id);
  if (!widget) return false;
  // Inside the visible columns, and free.
  return col + sizeOf(widget, size).cols <= viewCols() && canPlace(layout, WIDGETS, id, size, col, row);
}

// Does this widget fit anywhere on the whole grid in this size? (Used to grey out the size choices in the list.)
function fitsSomewhere(widget: Widget, size: SizeId): boolean {
  // Try every cell as the top-left corner.
  for (let row = 0; row < ROWS; row++) {
    for (let col = 0; col < MAX_COLS; col++) {
      // One free place is enough.
      if (canPlace(layout, WIDGETS, widget.id, size, col, row)) return true;
    }
  }
  // No place found.
  return false;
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

// Put the widget that is being added at (col, row), if it fits there. Then leave "adding".
function placeAdded(col: number, row: number): void {
  // Nothing is being added, or it does not fit here: do nothing.
  if (adding === null || !canPlaceHere(adding.id, adding.size, col, row)) return;
  // Add it to the layout and save.
  layout.push({ id: adding.id, col, row, size: adding.size });
  saveLayout(layout);
  // Adding is finished.
  adding = null;
  // Draw again (the island takes the width it needs now).
  render();
}

// Remove the widget with this id from Home (its box is kept, in case it is added again).
function removeWidget(id: string): void {
  // Keep every placement except this one.
  layout = layout.filter((p) => p.id !== id);
  // Save and draw again (render also tells the widget it is no longer on screen, and the island may get narrower).
  saveLayout(layout);
  render();
}

// Give a placed widget its next size (small, medium, big, small ...). A size that does not fit at its place (something is in the way) is skipped. When no other size fits, the tile shakes a little and nothing changes.
function resizeWidget(place: Placement, tile: HTMLElement): void {
  // Where the current size is in the list of sizes.
  const here = SIZE_IDS.indexOf(place.size);
  // Try the other two sizes, the next one first.
  for (let step = 1; step < SIZE_IDS.length; step++) {
    // The size to try (the list wraps around: after big comes small).
    const next = SIZE_IDS[(here + step) % SIZE_IDS.length];
    // It fits at the same place: use it.
    if (canPlace(layout, WIDGETS, place.id, next, place.col, place.row)) {
      place.size = next;
      // Save and draw again (the island may get wider).
      saveLayout(layout);
      render();
      return;
    }
  }
  // Nothing fits: a short shake tells the user "no room". The class is taken off when the shake is over, so it can shake again next time.
  tile.classList.add("home-nope");
  tile.addEventListener("animationend", () => tile.classList.remove("home-nope"), { once: true });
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
    // Moved to a free spot that is different from the old one: store the new place and save.
    if (!cancelled && target && (target.col !== place.col || target.row !== place.row)) {
      place.col = target.col;
      place.row = target.row;
      saveLayout(layout);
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

// Draw the dashed cells (and the ghost): ROWS rows and as many columns as are on screen. While a widget is being added, the cells where it fits are marked "free" and can be clicked.
function renderCells(cols: number): void {
  // The new cells, collected here and put into the layer in one go.
  const nodes: HTMLElement[] = [];
  // The widget being added (if any), to show its ghost when the pointer is over a free cell.
  const addingWidget = adding === null ? undefined : widgetById(adding.id);
  // Which cells are covered by a tile (written as "col,row"). Those cells draw no dashed line of their own, because the tile draws its own dashed outline in edit mode.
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
      // Free = a widget is being added and its top-left corner may be put here.
      const free = adding !== null && canPlaceHere(adding.id, adding.size, col, row);
      // home.css highlights free cells.
      cell.dataset.free = free ? "true" : "false";
      // home.css hides the dashed line of a cell that lies under a tile.
      cell.dataset.used = used.has(`${col},${row}`) ? "true" : "false";
      // A free cell reacts: the ghost shows the footprint on hover, a click places the widget.
      if (free && addingWidget && adding) {
        // The size being added (copied, because "adding" can change before the pointer arrives).
        const addingSize = adding.size;
        cell.addEventListener("pointerenter", () => showGhost(addingWidget, addingSize, col, row));
        cell.addEventListener("pointerleave", () => (ghost.hidden = true));
        cell.addEventListener("click", () => placeAdded(col, row));
      }
      // Collect the cell.
      nodes.push(cell);
    }
  }
  // Put the cells and the ghost (last, so it is drawn on top) into the layer. The ghost starts hidden.
  ghost.hidden = true;
  cellsLayer.replaceChildren(...nodes, ghost);
}

// Draw the "Add widget" list: one card per widget that is not on Home yet, with a Small / Medium / Big choice on it.
function renderPicker(): void {
  // Closed: hide it and stop here.
  picker.hidden = !pickerOpen;
  if (!pickerOpen) return;
  // The widgets that are not placed.
  const free = WIDGETS.filter((w) => !layout.some((p) => p.id === w.id));
  // None left: say so.
  if (free.length === 0) {
    picker.innerHTML = `<div class="home-empty">All widgets are on Home.</div>`;
    return;
  }
  // One card per widget: its name, and one button per size (name and cells). A size that fits nowhere (no free space, even in the widest grid) is greyed out (disabled).
  picker.innerHTML = free
    .map((w) => {
      // The three size buttons of this widget.
      const chips = w.sizes
        .map((s) => `<button type="button" class="home-pick" data-pick="${w.id}" data-size="${s.id}"${fitsSomewhere(w, s.id) ? "" : " disabled"}>${SIZE_LABELS[s.id]}<span class="home-pick-size">${s.cols} x ${s.rows}</span></button>`)
        .join("");
      // The card: the name on top, the three size buttons under it.
      return `<div class="home-card"><div class="home-card-name">${w.label}</div><div class="home-card-sizes">${chips}</div></div>`;
    })
    .join("");
}

// Draw everything: the tiles, the cells, the buttons, the list, and the width of the island. Also tell every widget whether it is on screen now.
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
    // In edit mode the tile gets a remove button, a size button and can be dragged.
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
      // The size button: one letter (S, M or B) for the size it has now; a click gives the next size.
      const resize = document.createElement("button");
      resize.type = "button";
      resize.className = "home-size";
      resize.textContent = SIZE_LABELS[size.id].charAt(0);
      resize.title = `${SIZE_LABELS[size.id]} (${size.cols} x ${size.rows}). Click for the next size.`;
      resize.setAttribute("aria-label", `Change the size of ${widget.label}`);
      resize.addEventListener("click", () => resizeWidget(place, tile));
      resize.addEventListener("pointerdown", (e) => e.stopPropagation());
      tile.appendChild(resize);
      // Pressing anywhere else on the tile starts a drag.
      tile.addEventListener("pointerdown", (e) => startDrag(e, place, widget, tile));
    }
    // Collect the tile.
    tiles.push(tile);
  }
  // Replace everything in the grid with the new tiles.
  grid.replaceChildren(...tiles);
  // Tell home.css what is going on: edit look (dashed cells) is on while editing or adding.
  page.dataset.edit = editing || adding !== null ? "on" : "off";
  // Adding mode (the free cells are clickable).
  page.dataset.adding = adding !== null ? "true" : "false";
  // While editing, a click inside the page must not close the island (tabs.ts looks for this attribute).
  page.toggleAttribute("data-keep-open", editing || adding !== null || pickerOpen);
  // The buttons: their text and whether they look "pressed". The Add button exists only in edit mode.
  editButton.textContent = editing ? "Done" : "Edit";
  editButton.dataset.on = editing ? "true" : "false";
  addButton.hidden = !editing;
  addButton.textContent = adding !== null ? "Cancel" : "+ Add widget";
  addButton.dataset.on = adding !== null || pickerOpen ? "true" : "false";
  // The cells and the list.
  renderCells(cols);
  renderPicker();
  // Tell every built widget: on screen (Home is on and it is placed) or not.
  for (const widget of WIDGETS) {
    // A widget that was never built has nothing running, so it is skipped.
    if (!boxes.has(widget.id)) continue;
    // True only when Home is on screen AND this widget has a place.
    widget.setActive?.(homeOn && layout.some((p) => p.id === widget.id));
  }
}

// A click on one of the two buttons at the top right.
function onBarClick(event: Event): void {
  // Which button was it? (The text inside the button can be the click target, so look for the button around it.)
  const button = (event.target as Element).closest<HTMLElement>("[data-act]");
  if (!button) return;
  if (button.dataset.act === "add") {
    // While placing a widget this button says "Cancel": stop placing. Otherwise open or close the list.
    if (adding !== null) {
      adding = null;
      pickerOpen = false;
    } else {
      pickerOpen = !pickerOpen;
    }
  } else if (button.dataset.act === "edit") {
    // Edit / Done: switch edit mode, and drop anything half done.
    editing = !editing;
    adding = null;
    pickerOpen = false;
  }
  // Draw again.
  render();
}

// A click inside the "Add widget" list: the user picked a widget and a size. Close the list and wait for a click on a free spot.
function onPickerClick(event: Event): void {
  // Which size button was it?
  const pick = (event.target as Element).closest<HTMLButtonElement>("[data-pick]");
  // Not a size button, or a greyed-out one: ignore.
  if (!pick || pick.disabled) return;
  // Remember the choice (the widget and its size), close the list.
  adding = { id: pick.dataset.pick ?? "", size: (pick.dataset.size as SizeId) ?? "medium" };
  pickerOpen = false;
  // Draw again: the island widens and the free spots are highlighted now.
  render();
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
    // The parts: a stage (a box the other layers are laid over exactly) holding the dashed cells (behind), the tile grid and the (hidden) widget list, and the buttons at the top right (the Add button is hidden until edit mode).
    page.innerHTML = `
      <div class="home-stage">
        <div class="home-cells"></div>
        <div class="home-grid"></div>
        <div class="home-picker" hidden></div>
      </div>
      <div class="home-bar">
        <button type="button" class="home-btn" data-act="edit">Edit</button>
        <button type="button" class="home-btn" data-act="add" hidden>+ Add widget</button>
      </div>`;
    // Find the parts and remember them.
    cellsLayer = find(".home-cells");
    grid = find(".home-grid");
    picker = find(".home-picker");
    addButton = find('[data-act="add"]');
    editButton = find('[data-act="edit"]');
    // The ghost's class (it is put into the cells layer by renderCells).
    ghost.className = "home-ghost";
    // Listen to the buttons and to the list.
    find(".home-bar").addEventListener("click", onBarClick);
    picker.addEventListener("click", onPickerClick);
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
  // Called by tabs.ts: true = Home is on screen, false = it is not. When it goes away, edit mode ends (so it never stays on by accident).
  setActive: (on) => {
    // Remember it.
    homeOn = on;
    // Not built yet: nothing to update.
    if (!grid) return;
    // Leaving Home (or closing the island): drop edit mode and anything half done.
    if (!on) {
      editing = false;
      adding = null;
      pickerOpen = false;
    }
    // Draw again, which also tells the widgets and gives the island the right width (the normal width when another tab is chosen).
    render();
  },
};
