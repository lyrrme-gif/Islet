// tabs.ts: the tab system. A tab is one page inside the OPEN island (Clock, Timer, later Home, Music ...). This file keeps the list of tabs, builds the dock (the little bar of icons under the island), and shows the chosen tab. Each tab lives in its own file and only says what it is (see the Tab type).

// (The look of the tab area and the dock is in src/tabs/tabs.css, loaded by a link in index.html.)
// Bring in the island's state: it remembers the mode (open / closed ...) and which tab is chosen.
import { state } from "../state";

// What a tab is: a name for the code, a name for people, an icon, a function that builds its page once, and an optional switch that says "you are on screen now" or "you are not".
export type Tab = {
  // A short name for the code, for example "clock". It must be different for every tab.
  id: string;
  // The name people read (shown as the tooltip of the dock button).
  label: string;
  // The icon, as the text of an SVG picture on a 20 x 20 grid.
  icon: string;
  // Builds the page of this tab. It is called once, at start.
  build: () => HTMLElement;
  // Optional. Called with true when this tab is on screen (the island is open AND this tab is chosen) and with false when it is not. A tab uses it to stop its own work (timers, animations) while nobody sees it.
  setActive?: (on: boolean) => void;
};

// The tabs, in the order of the dock. Filled by initTabs.
let list: Tab[] = [];
// The page of every tab (built once), found by the tab's id.
const views = new Map<string, HTMLElement>();
// The dock button of every tab, found by the tab's id.
const buttons = new Map<string, HTMLButtonElement>();

// Tell every tab whether it is on screen right now. A tab is on screen only when the island is open AND it is the chosen tab.
function syncActive(): void {
  // Is the island open? Only then can anyone see a tab.
  const open = state.mode === "open";
  // Walk through the tabs and tell each one (tabs without a setActive are skipped by the "?.").
  for (const tab of list) tab.setActive?.(open && tab.id === state.tab);
}

// Choose a tab by its id: show its page, light up its dock button, and tell the tabs who is on screen.
export function setTab(id: string): void {
  // An id that is not in the list is a mistake in the code, so say so clearly instead of showing nothing.
  if (!list.some((tab) => tab.id === id)) throw new Error(`setTab: there is no tab called "${id}"`);
  // Remember the choice.
  state.tab = id;
  // Show the chosen page and hide the others (style.css shows only the one with data-active="true").
  for (const [tabId, view] of views) view.dataset.active = String(tabId === id);
  // Light up the chosen dock button and dim the others.
  for (const [tabId, button] of buttons) {
    // The look reads data-active.
    button.dataset.active = String(tabId === id);
    // Screen readers read aria-pressed ("this button is on").
    button.setAttribute("aria-pressed", String(tabId === id));
  }
  // Tell the tabs who is on screen now.
  syncActive();
}

// Build the tab system. main.ts calls this once with the list of tabs, the area inside the island (where the pages go) and the dock box (where the buttons go).
export function initTabs(tabs: Tab[], area: HTMLElement, dock: HTMLElement): void {
  // Remember the list.
  list = tabs;
  // Walk through the tabs: build each page and each dock button.
  for (const tab of tabs) {
    // Build the page of the tab and mark it with a class, so the CSS knows it is a tab page.
    const view = tab.build();
    // The class for the tab page rules in tabs.css.
    view.classList.add("tab-view");
    // Put the page into the island's tab area.
    area.appendChild(view);
    // Remember it by its id.
    views.set(tab.id, view);
    // Make the dock button: a real button, so the keyboard can reach it too.
    const button = document.createElement("button");
    // The class for the dock button rules in tabs.css.
    button.className = "dock-btn";
    // A plain button (not a form button).
    button.type = "button";
    // The tooltip and the name a screen reader says.
    button.title = tab.label;
    // The same name for screen readers.
    button.setAttribute("aria-label", tab.label);
    // Draw the icon inside the button.
    button.innerHTML = tab.icon;
    // A click on the button chooses this tab.
    button.addEventListener("click", () => setTab(tab.id));
    // Put the button into the dock.
    dock.appendChild(button);
    // Remember it by its id.
    buttons.set(tab.id, button);
  }
  // A click on a button or a field inside the tab area must NOT reach the island, because a click on the island closes it. A click on an empty part still closes it.
  area.addEventListener("click", (event) => {
    // Which thing was clicked.
    const target = event.target as HTMLElement;
    // If it is something you press or type in, keep the island open by stopping the click here.
    if (target.closest("button, input, select, textarea, a, [data-keep-open]")) event.stopPropagation();
  });
  // Choose the tab the state remembers (at the start it is the first one). If that id is unknown, fall back to the first tab.
  setTab(tabs.some((tab) => tab.id === state.tab) ? state.tab : tabs[0].id);
  // When the island opens or closes (notch.ts sends this message from setMode), tell the tabs again who is on screen.
  window.addEventListener("notch-mode-changed", syncActive);
}
