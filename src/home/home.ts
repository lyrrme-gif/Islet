// home.ts: the Home tab. It is a grid of widget tiles (4 columns x 2 rows, the size of the open island). Which widget sits where is the LAYOUT (layout.ts), saved in the browser storage. Every widget lives in its own file in this folder; a new widget = one new line in WIDGETS below. The look is in home.css.

// Bring in the Tab type (what a tab must have) from the tab system.
import type { Tab } from "../tabs/tabs";
// Bring in the Widget type (what a widget must have).
import type { Widget } from "./widgets";
// Bring in the widgets.
import { clockAnalogWidget, clockDigitalWidget } from "./clock";
import { dateWidget } from "./date";
import { calendarWidget } from "./calendar";
// Bring in the layout tools: where each widget sits, and loading it.
import { loadLayout, type Placement } from "./layout";

// Every widget that exists, in the order they are listed (later: in the "Add widget" list).
const WIDGETS: Widget[] = [clockAnalogWidget, clockDigitalWidget, dateWidget, calendarWidget];

// The boxes of the widgets. A widget is built ONE time, when it is first placed, and the box is kept (so removing and adding a widget again never builds it twice).
const boxes = new Map<string, HTMLElement>();
// Where each widget sits now (filled in build()).
let layout: Placement[] = [];
// The grid element that holds the tiles (filled in build()).
let grid: HTMLElement;
// True while the Home tab is on screen (the island is open AND Home is chosen).
let homeOn = false;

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

// Draw the tiles: one per placed widget, at its place in the grid. Also tell every widget whether it is on screen now.
function render(): void {
  // The new tiles, collected here and put into the grid in one go.
  const tiles: HTMLElement[] = [];
  // Walk through the placed widgets.
  for (const place of layout) {
    // The widget with this id (a widget that no longer exists is skipped).
    const widget = WIDGETS.find((w) => w.id === place.id);
    if (!widget) continue;
    // The tile.
    const tile = document.createElement("div");
    // Its class, so home.css can style it.
    tile.className = "home-tile";
    // The widget's id as a data-attribute (handy for the CSS and for tests).
    tile.dataset.widget = widget.id;
    // Where the tile sits: "start / span N" = begin at this line and cover N columns / rows (grid lines count from 1).
    tile.style.gridColumn = `${place.col + 1} / span ${widget.cols}`;
    tile.style.gridRow = `${place.row + 1} / span ${widget.rows}`;
    // Put the widget's own box into the tile.
    tile.appendChild(boxFor(widget));
    // Collect the tile.
    tiles.push(tile);
  }
  // Replace everything in the grid with the new tiles.
  grid.replaceChildren(...tiles);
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
    // The page (tabs.ts adds the class "tab-view" to it).
    const page = document.createElement("div");
    // Its class, so home.css can style it.
    page.className = "home";
    // The grid box inside the page.
    grid = document.createElement("div");
    // Its class, so home.css can lay it out.
    grid.className = "home-grid";
    // Put the grid into the page.
    page.appendChild(grid);
    // Load the saved layout (or the default one) and draw it.
    layout = loadLayout(WIDGETS);
    render();
    // Give the page back to tabs.ts.
    return page;
  },
  // Called by tabs.ts: true = Home is on screen, false = it is not. Remember it and tell the widgets (so they start or stop their own work).
  setActive: (on) => {
    // Remember it.
    homeOn = on;
    // Not built yet: nothing to update.
    if (!grid) return;
    // Draw again, which also tells the widgets.
    render();
  },
};
