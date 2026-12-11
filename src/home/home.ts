// home.ts: the Home tab. It is a grid of widget tiles (4 columns x 2 rows, the size of the open island). For now the only widget is the Clock; more (music, to-do, calendar, weather ...) come as own steps, each in its own file in this folder. The look is in home.css.

// Bring in the Tab type (what a tab must have) from the tab system.
import type { Tab } from "../tabs/tabs";
// Bring in the Widget type (what a widget must have).
import type { Widget } from "./widgets";
// Bring in the Clock widget.
import { clockWidget } from "./clock";

// The widgets on the Home grid, in the order they are placed. A new widget = one new line here.
const WIDGETS: Widget[] = [clockWidget];

// The Home tab: its id, its name, its icon (a house, on a 20 x 20 grid) and the functions that build and run its page.
export const homeTab: Tab = {
  // The name for the code.
  id: "home",
  // The name people read.
  label: "Home",
  // The icon: a house outline. "currentColor" means "use the text colour", so the dock can make it white or blue.
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3.5 9.2 10 3.6l6.5 5.6V16a.9.9 0 0 1-.9.9H12v-4.4H8v4.4H4.4a.9.9 0 0 1-.9-.9z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/></svg>`,
  // Builds the page once, at start: a grid box with one tile per widget.
  build: () => {
    // The grid box.
    const page = document.createElement("div");
    // Its class, so home.css can lay it out.
    page.className = "home";
    // Walk through the widgets: each gets a tile that covers its columns and rows.
    for (const widget of WIDGETS) {
      // The tile.
      const tile = document.createElement("div");
      // Its class, so home.css can style it.
      tile.className = "home-tile";
      // The widget's id as a data-attribute (handy for the CSS and for tests).
      tile.dataset.widget = widget.id;
      // "span N" = cover N columns / rows.
      tile.style.gridColumn = `span ${widget.cols}`;
      tile.style.gridRow = `span ${widget.rows}`;
      // Put the widget's own box into the tile and the tile into the grid.
      tile.appendChild(widget.build());
      page.appendChild(tile);
    }
    // Give the page back to tabs.ts.
    return page;
  },
  // Called by tabs.ts: true = Home is on screen, false = it is not. Pass it on to every widget so they can start or stop their own work.
  setActive: (on) => {
    // Tell each widget (widgets without a setActive are skipped by the "?.").
    for (const widget of WIDGETS) widget.setActive?.(on);
  },
};
