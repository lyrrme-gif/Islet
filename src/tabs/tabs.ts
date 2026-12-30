// tabs.ts: the tab system. A tab is one page inside the OPEN island (Home, Timer, Clipboard ...). This file keeps the list of tabs, builds the TOP BAR inside the island, and shows the chosen tab. Each tab lives in its own file and only says what it is (see the Tab type).
//
// The top bar:
//   - top left: one round icon per tab; the chosen one sits on a lighter pill that slides to it; an item can carry a small number badge (the Clipboard shows how many cards it holds),
//   - top right: the WIDGET button (opens Home in edit mode, to add and remove widgets) and the SETTINGS button (opens the settings window).
// The dock under the island is not used any more (it stays hidden).

// (The look of the tab area and the top bar is in src/tabs/tabs.css, loaded by a link in index.html.)
// Bring in the function that calls Rust (the settings button uses it).
import { invoke } from "@tauri-apps/api/core";
// Bring in the island's state: it remembers the mode (open / closed ...) and which tab is chosen.
import { state } from "../state";
// The song playing now (shared with the music pill), so the island can open on the Music tab while a song plays.
import { musicNow } from "../popups/music";

// What a tab is: a name for the code, a name for people, an icon, a function that builds its page once, and an optional switch that says "you are on screen now" or "you are not".
export type Tab = {
  // A short name for the code, for example "home". It must be different for every tab.
  id: string;
  // The name people read (shown as a tooltip on the dock icon).
  label: string;
  // The icon, as the text of an SVG picture on a 20 x 20 grid.
  icon: string;
  // Builds the page of this tab. It is called once, at start.
  build: () => HTMLElement;
  // Optional. Called with true when this tab is on screen (the island is open AND this tab is chosen) and with false when it is not. A tab uses it to stop its own work (timers, animations) while nobody sees it.
  setActive?: (on: boolean) => void;
};

// The widget picture (three squares and a plus) of the widget button, on the same 20 x 20 grid as the tab icons.
// The search pill and the pins.
import { initTabSearch } from "./tabsearch";
const WIDGET_ICON =
  '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="3.2" y="3.2" width="5.6" height="5.6" rx="1.7"/><rect x="11.2" y="3.2" width="5.6" height="5.6" rx="1.7"/><rect x="3.2" y="11.2" width="5.6" height="5.6" rx="1.7"/><path d="M14 11.4v5.2M11.4 14h5.2"/></svg>';
// The check picture of the Done button and the plus picture of the Add button (both only while editing widgets).
export const DONE_ICON =
  '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 10.5l3.4 3.4L15 7"/></svg>';
const ADD_ICON =
  '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M10 4.5v11M4.5 10h11"/></svg>';
// The two crossing arrows of the shuffle button.
const SHUFFLE_ICON =
  '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h2.5c4 0 5 8 9 8H17M3 14h2.5c4 0 5-8 9-8H17M14.5 3.5 17 6l-2.5 2.5M14.5 11.500 17 14l-2.5 2.5"/></svg>';
// The half-filled circle of the theme button.
const THEME_ICON =
  '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7"><circle cx="10" cy="10" r="6.5"/><path d="M10 3.5a6.5 6.5 0 0 1 0 13z" fill="currentColor"/></svg>';
// The gear picture of the settings button.
const GEAR_ICON =
  '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><path d="M17.53 8.94L17.53 11.06L15.60 11.50L15.02 12.90L16.07 14.57L14.57 16.07L12.90 15.02L11.50 15.60L11.06 17.53L8.94 17.53L8.50 15.60L7.10 15.02L5.43 16.07L3.93 14.57L4.98 12.90L4.40 11.50L2.47 11.06L2.47 8.94L4.40 8.50L4.98 7.10L3.93 5.43L5.43 3.93L7.10 4.98L8.50 4.40L8.94 2.47L11.06 2.47L11.50 4.40L12.90 4.98L14.57 3.93L16.07 5.43L15.02 7.10L15.60 8.50Z"/><circle cx="10" cy="10" r="2.4"/></svg>';

// The tabs, in the order of the pages. Filled by initTabs.
let list: Tab[] = [];
// The page of every tab (built once), found by the tab's id.
const views = new Map<string, HTMLElement>();
// The real dock button of every tab, found by the tab's id.
const buttons = new Map<string, HTMLButtonElement>();
// The ids of the tabs that are switched OFF in the settings. Their dock items are hidden and the dock never picks them (see setTabOptions).
const off = new Set<string>();
// Does the island always open on the Home tab? (the setting "Open on Home every time"; setTabOptions fills it)
let homeOnOpen = true;
// Was the island open at the last mode change? It lets the code see the moment the island goes from not open to open.
let wasOpen = false;
// The little numbers on dock items (tab id -> how many). 0 or missing = no badge. Kept here so a number that arrives before the dock is built is not lost.
const badges = new Map<string, number>();
// The lighter pill behind the chosen tab icon, and the widget button (it is hidden when the Home tab is off).
let pillEl: HTMLElement | null = null;
let widgetBtn: HTMLButtonElement | null = null;
// Is the pill-follow loop running (see trackPill)?
let tracking = false;
// The time (milliseconds, from performance.now) until which the pill-follow loop keeps running.
let trackEnd = 0;

// Tell every tab whether it is on screen right now. A tab is on screen only when the island is open AND it is the chosen tab.
function syncActive(): void {
  // Is the island open? Only then can anyone see a tab.
  const open = state.mode === "open";
  // Walk through the tabs and tell each one (tabs without a setActive are skipped by the "?.").
  for (const tab of list) if (!(open && tab.id === state.tab)) tab.setActive?.(false);
  // Then the one tab that is on screen.
  if (open) list.find((tab) => tab.id === state.tab)?.setActive?.(true);
}

// The button the pill must sit under: the chosen tab's own button.
function pillTarget(): HTMLElement | null {
  return buttons.get(state.tab) ?? null;
}

// Put the lighter pill behind the chosen item (it slides there, the CSS gives it the glide).
function placePill(): void {
  // The button to sit under. Without it (or without the pill) there is nothing to place.
  const target = pillTarget();
  if (!target || !pillEl) return;
  // The pill is exactly as wide as the item and starts at its left edge.
  pillEl.style.width = `${target.offsetWidth}px`;
  pillEl.style.transform = `translateX(${target.offsetLeft}px)`;
}

// Keep the pill glued to its item for a while. Items slide in and out when the capsule folds and unfolds, so their places change every frame for about half a second. (Calling it again just extends the time.)
function trackPill(ms = 600): void {
  // Run until this moment.
  trackEnd = performance.now() + ms;
  // The loop is already running: it will see the new end time by itself.
  if (tracking) return;
  // Mark the loop as running.
  tracking = true;
  // One frame of the loop.
  const tick = (): void => {
    // Put the pill where its item is right now.
    placePill();
    // Time is not over: do it again next frame. Otherwise stop.
    if (performance.now() < trackEnd) requestAnimationFrame(tick);
    else tracking = false;
  };
  // First frame.
  requestAnimationFrame(tick);
}

// The icon (SVG text) of a tab, or null when there is no such tab. The shortcut pills use it so they look like the dock.
export function tabIcon(id: string): string | null {
  // Look the tab up in the list.
  return list.find((tab) => tab.id === id)?.icon ?? null;
}

// Show a small number on a tab's dock item (the Clipboard uses it for its cards). 0 removes the badge.
export function setTabBadge(id: string, count: number): void {
  // Remember it (also when the dock is not built yet).
  badges.set(id, count);
  // The dock item of that tab (not built yet: nothing to draw now, initTabs draws every badge).
  const button = buttons.get(id);
  if (!button) return;
  // Draw it.
  paintBadge(button, count);
  // The item got wider or narrower, so the pill and the click rectangle must follow.
  trackPill(400);
  window.dispatchEvent(new Event("notch-reshaped"));
}

// Draw (or remove) the badge inside one dock button.
function paintBadge(button: HTMLButtonElement, count: number): void {
  // The old badge, if there is one.
  button.querySelector(".dock-badge")?.remove();
  // No number: the item goes back to the plain round size.
  if (count <= 0) {
    delete button.dataset.badge;
    return;
  }
  // A number: the item gets wider (the CSS reads data-badge) and shows the number in a small bubble. More than 99 is written 99+.
  button.dataset.badge = "true";
  const bubble = document.createElement("span");
  bubble.className = "dock-badge";
  bubble.textContent = count > 99 ? "99+" : String(count);
  button.append(bubble);
}

// Is there a tab with this id, and is it switched on?
export function hasTab(id: string): boolean {
  return list.some((tab) => tab.id === id) && !off.has(id);
}

// Choose a tab by its id: show its page, light up its dock item, slide the pill, and tell the tabs who is on screen.
export function setTab(id: string): void {
  // An id that is not in the list is a mistake in the code, so say so clearly instead of showing nothing.
  if (!list.some((tab) => tab.id === id)) throw new Error(`setTab: there is no tab called "${id}"`);
  // Remember the choice.
  state.tab = id;
  // Show the chosen page and hide the others (tabs.css shows only the one with data-active="true").
  for (const [tabId, view] of views) view.dataset.active = String(tabId === id);
  // Light up the chosen dock item and dim the others.
  for (const [tabId, button] of buttons) {
    // The look reads data-active.
    button.dataset.active = String(tabId === id);
    // Screen readers read aria-pressed ("this button is on").
    button.setAttribute("aria-pressed", String(tabId === id));
  }
  // Slide the pill under the chosen item.
  placePill();
  // Tell the tabs who is on screen now.
  syncActive();
  // And the activity manager: it leaves out the side pill of the tab on screen.
  window.dispatchEvent(new Event("tab-changed"));
}

// A tab icon was pressed (mouse or keyboard): choose that tab.
function pick(id: string): void {
  // Choose the tab.
  setTab(id);
}

// Build one dock button: only the icon (the name becomes a tooltip).
function makeItem(icon: string, label: string): HTMLButtonElement {
  // A real button, so the keyboard can reach it too.
  const item = document.createElement("button");
  // A plain button (not a form button).
  item.type = "button";
  // The class for the item rules in tabs.css.
  item.className = "dock-item";
  // The icon in its own box.
  item.innerHTML = `<span class="dock-icon">${icon}</span>`;
  // The name is not drawn (icons only, like the reference), but people still get it as a tooltip and a screen reader says it.
  item.title = label;
  item.setAttribute("aria-label", label);
  // Give the item back.
  return item;
}

// Switch tabs on or off and the dock on or off (the Tabs settings). enabledIds = the tabs that stay on. The dock shows only when dockOn is true AND at least two tabs are on (one tab needs no bar to choose from). main.ts calls this once after initTabs and again whenever one of those settings changes.
// homeFirst = true: every time the island opens it shows the Home tab first (the setting "Open on Home every time").
export function setTabOptions(enabledIds: string[], dockOn: boolean, homeFirst = true): void {
  // Remember the choice (it is used when the island opens, see the notch-mode-changed listener below).
  homeOnOpen = homeFirst;
  // Before initTabs there is nothing to switch, so do nothing.
  if (list.length === 0) return;
  // Keep only the ids that really are tabs, in the list's order.
  const keep = list.filter((tab) => enabledIds.includes(tab.id)).map((tab) => tab.id);
  // If nothing is left, the first tab stays on, so there is always one tab to show.
  if (keep.length === 0) keep.push(list[0].id);
  // Forget the old "off" list and make it again from scratch.
  off.clear();
  // Walk through every tab: remember the ones that are off, and hide or show their dock items.
  for (const tab of list) {
    // Is this tab switched off?
    const isOff = !keep.includes(tab.id);
    // Remember it.
    if (isOff) off.add(tab.id);
    // tabs.css hides an item that carries data-off="true".
    buttons.get(tab.id)!.dataset.off = String(isOff);
  }
  // The widget button edits Home, so it is only there while the Home tab is on.
  if (widgetBtn) widgetBtn.hidden = !keep.includes("home") || state.tab !== "home";
  // The tab icons: shown only with the setting on and two or more tabs on (tabs.css reads data-tabicons).
  document.documentElement.dataset.tabicons = dockOn && keep.length > 1 ? "on" : "off";
  // If the chosen tab was switched off, go to the first tab that is on (setTab also puts the pill right). Otherwise only the pill needs a new place, because the items next to it may have moved.
  if (off.has(state.tab)) setTab(keep[0]);
  else placePill();
  // Tell click-through that the dock may have changed (it watches this message and sends Rust the new dock rectangle).
  window.dispatchEvent(new Event("notch-reshaped"));
}

// Show or hide the name of the chosen tab (the setting "Name of the open tab"; main.ts calls this).
export function setTabName(value: string): void {
  document.documentElement.dataset.tabname = value; // tabs.css reads it
  placePill(); // the chosen button changed width, so the pill follows
}

// Build the tab system. main.ts calls this once with the list of tabs and the area inside the island (where the pages and the top bar go).
export function initTabs(tabs: Tab[], area: HTMLElement): void {
  // Remember the list.
  list = tabs;
  // The dock under the island holds nothing any more, so it is switched off (tabs.css and clickthrough.ts read this).
  document.documentElement.dataset.dock = "off";
  // The lighter pill behind the chosen icon (it sits under the icons).
  pillEl = document.createElement("div");
  pillEl.className = "dock-pill";
  // The row that holds the tab icons.
  const row = document.createElement("div");
  row.className = "dock-row";
  // Build every page first (in the list's order).
  for (const tab of tabs) {
    // Build the page of the tab and mark it with a class, so the CSS knows it is a tab page.
    const view = tab.build();
    // The class for the tab page rules in tabs.css.
    view.classList.add("tab-view");
    // Put the page into the island's tab area.
    area.appendChild(view);
    // Remember it by its id.
    views.set(tab.id, view);
  }
  // Make one button for each tab, in the list's order.
  for (const tab of tabs) {
    // The button with the tab's icon.
    const button = makeItem(tab.icon, tab.label);
    // The tab's name beside the icon (tabs.css shows it only on the chosen tab).
    const name = document.createElement("span"); // its own box
    name.className = "dock-name"; // the class for tabs.css
    name.textContent = tab.label; // the tab's name
    button.append(name); // after the icon
    // A press (mouse or keyboard) chooses the tab.
    button.addEventListener("click", () => pick(tab.id));
    // Put the button into the row and remember it by its id.
    row.appendChild(button);
    buttons.set(tab.id, button);
    // A badge number that arrived early.
    paintBadge(button, badges.get(tab.id) ?? 0);
  }
  // Top left: the pill (lowest) and the icons on it.
  const left = document.createElement("div");
  left.className = "topbar-tabs";
  left.append(pillEl, row);
  // Top right: the widget button and the settings button.
  const right = document.createElement("div");
  right.className = "topbar-side";
  // The widget button: go to Home, then tell home.ts to start editing.
  widgetBtn = makeItem(WIDGET_ICON, "Add or remove widgets");
  widgetBtn.addEventListener("click", () => {
    setTab("home");
    window.dispatchEvent(new Event("home-edit"));
  });
  // The settings button: the Rust command "taskbar_settings" opens (or raises) the settings window.
  const gear = makeItem(GEAR_ICON, "Settings");
  gear.addEventListener("click", () => void invoke("taskbar_settings").catch(() => {}));
  right.append(widgetBtn, gear);
  // Top right while editing widgets: Shuffle, Add (+) and then Done (check). home.ts listens for all three messages.
  const editBar = document.createElement("div");
  editBar.className = "topbar-edit";
  const add = makeItem(ADD_ICON, "Add widget"); // opens the widget gallery
  add.addEventListener("click", () => window.dispatchEvent(new Event("home-add")));
  const done = makeItem(DONE_ICON, "Done"); // saves and ends editing
  done.addEventListener("click", () => window.dispatchEvent(new Event("home-done")));
  const shuffle = makeItem(SHUFFLE_ICON, "Shuffle widgets"); // random widgets, placed a new way
  shuffle.addEventListener("click", () => window.dispatchEvent(new Event("home-shuffle")));
  const theme = makeItem(THEME_ICON, "Theme of all widgets"); // glass, dark, light for everything on Home
  theme.addEventListener("click", () => window.dispatchEvent(new Event("home-theme")));
  editBar.append(shuffle, theme, add, done);
  // Put both ends of the bar (and the edit buttons) into the tab area, above the pages.
  area.append(left, right, editBar);
  // A click on a button or a field inside the tab area must NOT reach the island, because a click on the island closes it. A click on an empty part still closes it.
  area.addEventListener("click", (event) => {
    // Which thing was clicked.
    const target = event.target as HTMLElement;
    // If it is something you press or type in, keep the island open by stopping the click here.
    if (target.closest("button, input, select, textarea, a, [data-keep-open]")) event.stopPropagation();
  });
  // The search pill in the middle of the bar, and the pins (tabsearch.ts).
  initTabSearch(area, tabs, buttons, (id) => !off.has(id), setTab, () => { placePill(); window.dispatchEvent(new Event("notch-reshaped")); });
  // Choose the tab the state remembers (at the start it is the first one). If that id is unknown, fall back to the first tab.
  setTab(tabs.some((tab) => tab.id === state.tab) ? state.tab : tabs[0].id);
  // When the island opens or closes (notch.ts sends this message from setMode), tell the tabs again who is on screen and put the pill right (the bar has its real size by then).
  window.addEventListener("notch-mode-changed", () => {
    // Is the island open right now?
    const isOpen = state.mode === "open";
    // It has just gone from not open to open, the setting is on and the Home tab exists and is on: show Home first, but when a song is playing right now (and the Music tab is on) show the Music tab instead. Things that open the island FOR a tab (shortcut pills, the edge dock, a file drag) choose their tab AFTER opening, so they still win.
    if (isOpen && !wasOpen && homeOnOpen && list.some((tab) => tab.id === "home") && !off.has("home")) {
      // Is something playing right now (not paused) and is there a Music tab that is on?
      const musicFirst = musicNow(false)?.playing === true && list.some((tab) => tab.id === "music") && !off.has("music");
      setTab(musicFirst ? "music" : "home");
    }
    // Remember how it is now, for the next change.
    wasOpen = isOpen;
    syncActive();
    placePill();
  });
}
