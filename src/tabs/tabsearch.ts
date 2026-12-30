// tabsearch.ts: the SEARCH pill in the top bar and the PIN button. The pill shows every tab, the ones opened lately first (type to search them). The pin, top right on every tab but Home, keeps that tab's icon at the top left.
import type { Tab } from "./tabs"; // what a tab is
import { findApps } from "../home/pins"; // the installed apps
import { state } from "../state"; // which tab is on screen, and is the island open
import { setSearchSize } from "../notch"; // the search page's own island size

const KEY = "islet.unpinnedTabs"; // the tabs that are NOT pinned (so a new tab starts pinned)
const RECENT = "islet.recentTabs"; // the tabs opened lately, newest first

const SEARCH = `<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.2" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="m10.2 10.2 3 3" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>`;
const PIN = `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 2.5h5l-.7 4 2.2 2.500h-8L6.2 6.500zM8 9v4.500" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" stroke-linecap="round"/></svg>`;

// Read a saved list of tab ids.
function saved(key: string): string[] {
  try { return JSON.parse(localStorage.getItem(key) ?? "[]"); } catch { return []; } // broken or blocked: empty
}
// Keep a list for the next start.
function keep(key: string, ids: string[]): void {
  try { localStorage.setItem(key, JSON.stringify(ids)); } catch { /* blocked: it is not kept */ }
}
// Home is always pinned.
const unpinned = (): string[] => saved(KEY).filter((id) => id !== "home");

// Build the pill and the panel. isOn = the tab is switched on in Settings, open = go to a tab, changed = the top left icons changed.
export function initTabSearch(area: HTMLElement, tabs: Tab[], buttons: Map<string, HTMLButtonElement>, isOn: (id: string) => boolean, open: (id: string) => void, changed: () => void): void {
  const bar = document.createElement("label"); // the pill: a press anywhere on it starts typing
  bar.className = "tabfind";
  bar.dataset.keepOpen = ""; // a press here must not close the island
  bar.innerHTML = `${SEARCH}<input type="text" placeholder="Search" aria-label="Search tabs and apps" spellcheck="false">`;
  const input = bar.querySelector("input")!;
  const panel = document.createElement("div"); // the results
  panel.className = "tabfind-panel";
  panel.dataset.keepOpen = "";
  panel.hidden = true;

  // Hide the icons of unpinned tabs (tabsearch.css still shows the one you are on).
  const applyPins = (): void => {
    const off = unpinned();
    for (const [id, button] of buttons) button.dataset.unpinned = String(off.includes(id));
    changed();
  };
  // The island follows what the search shows: more things = bigger, fewer = smaller.
  let page = { width: 0, height: 0 }; // the size asked for now
  let pressing = false; // the pill is being pressed right now
  let glideTimer = 0; // ends the gliding of the page
  // Let the page glide with the island for a moment (tabsearch.css reads data-glide).
  const glide = (): void => {
    area.dataset.glide = "on";
    clearTimeout(glideTimer);
    glideTimer = window.setTimeout(() => delete area.dataset.glide, 600);
  };
  const resize = (): void => { if (pressing || panel.hidden || !page.width) return; glide(); setSearchSize(page); };
  // Work out the size for this many tab cards and app icons (the numbers match tabsearch.css and pins.css).
  const measure = (cards: number, apps: number): void => {
    const clamp = (value: number, low: number, high: number): number => Math.max(low, Math.min(high, value));
    const wanted = apps ? clamp(apps, 6, 12) * 58 - 5 : clamp(Math.ceil(Math.sqrt(cards * 2)), 3, 6) * 94 - 6; // the width of one row (many apps: wider before taller)
    const ends = ["topbar-tabs", "topbar-side"].reduce((sum, name) => sum + area.querySelector<HTMLElement>(`.${name}`)!.offsetWidth, 0); // the icons at both ends of the top bar
    const width = Math.max(wanted + 26, ends + 130 + 38, 340); // the top bar must still fit
    const inner = width - 26;
    const cardRows = Math.ceil(cards / Math.floor((inner + 6) / 94));
    const appRows = Math.ceil(apps / Math.floor((inner + 5) / 58));
    const tall = (cardRows ? cardRows * 68 - 6 : 0) + (appRows ? appRows * 58 - 5 : 0) + (cardRows && appRows ? 6 : 0);
    page = { width, height: Math.min(43 + (tall || 24) + 14, 340) }; // very many: the list scrolls
    resize();
  };
  // Nothing typed: every tab, the ones opened lately first. Typed: every tab whose name holds the words.
  const paint = (): void => {
    const words = input.value.trim().toLowerCase();
    const others = tabs.filter((tab) => isOn(tab.id)); // all of them: the search belongs to no tab
    const recent = saved(RECENT).flatMap((id) => others.filter((tab) => tab.id === id));
    const found = words ? others.filter((tab) => tab.label.toLowerCase().includes(words)) : [...recent, ...others.filter((tab) => !recent.includes(tab))]; // nothing typed: all of them
    const cards = found.map((tab) => {
      const card = document.createElement("button"); // one tab
      card.type = "button";
      card.className = "tabfind-go";
      card.innerHTML = `${tab.icon}<span></span>`;
      card.querySelector("span")!.textContent = tab.label;
      card.addEventListener("click", () => { close(); open(tab.id); });
      return card;
    });
    // Put everything in at once, then size the island for it.
    const fill = (apps: HTMLElement[]): void => {
      const count = apps[0]?.childElementCount ?? 0; // the icons in the apps row
      panel.replaceChildren(...cards, ...apps);
      if (!cards.length && !count) panel.textContent = words ? "Nothing has that name" : "No other tab";
      measure(cards.length, count);
    };
    // Typed words also find installed apps (they arrive a moment later).
    if (words) void findApps(words).then((apps) => { if (!panel.hidden && input.value.trim().toLowerCase() === words) fill(apps); }); // not if typed further meanwhile
    else fill([]);
  };
  // The island resizes only after the mouse button is let go: resizing while it is held moves the pill from under the pointer, and that click then closes the island.
  bar.addEventListener("pointerdown", () => { pressing = true; });
  window.addEventListener("pointerup", () => { if (!pressing) return; setTimeout(() => { pressing = false; resize(); }); }); // after the click has happened
  // Open the search page.
  const show = (): void => { panel.hidden = false; area.dataset.finding = "on"; paint(); };
  // Put everything back.
  const close = (): void => { if (!panel.hidden) { glide(); setSearchSize(null); } panel.hidden = true; delete area.dataset.finding; input.value = ""; input.blur(); };
  input.addEventListener("focus", show);
  input.addEventListener("input", show);
  input.addEventListener("keydown", (event) => {
    if (event.key === "Escape") close();
    if (event.key === "Enter") panel.querySelector<HTMLButtonElement>(".tabfind-go, .pin")?.click(); // the first one found
  });
  // Escape also works after a pin button was pressed (the typing field no longer has the focus then).
  window.addEventListener("keydown", (event) => { if (event.key === "Escape" && !panel.hidden) close(); });
  // A press anywhere else closes the panel.
  window.addEventListener("pointerdown", (event) => { if (!panel.hidden && !bar.contains(event.target as Node) && !panel.contains(event.target as Node)) close(); });
  // The pin button: top right, in the place the widget button has on Home.
  const side = area.querySelector<HTMLElement>(".topbar-side")!;
  const widgets = side.firstElementChild as HTMLElement; // the widget button
  const pin = document.createElement("button");
  pin.type = "button";
  pin.className = "dock-item tabpin";
  pin.innerHTML = `<span class="dock-icon">${PIN}</span>`;
  side.insertBefore(pin, widgets);
  // Show the right button for this tab, and light the pin when the tab is pinned.
  const sync = (): void => {
    const home = state.tab === "home";
    widgets.hidden = !home;
    pin.hidden = home;
    const pinned = !unpinned().includes(state.tab);
    pin.setAttribute("aria-pressed", String(pinned));
    pin.title = pinned ? "Unpin this tab" : "Pin this tab";
    pin.setAttribute("aria-label", pin.title);
  };
  pin.addEventListener("click", () => {
    const off = unpinned();
    keep(KEY, off.includes(state.tab) ? off.filter((id) => id !== state.tab) : [...off, state.tab]); // flip it
    applyPins();
    sync();
  });
  // Another tab: close the search, set the buttons, and remember it (only while someone can see it).
  window.addEventListener("tab-changed", () => {
    close();
    sync();
    if (state.mode === "open") keep(RECENT, [state.tab, ...saved(RECENT).filter((id) => id !== state.tab)]);
  });
  window.addEventListener("notch-mode-changed", close); // the island closed
  area.append(bar, panel);
  // Put the pill in the middle; when the tab icons reach that far, move it into the free room and make it narrower.
  const left = area.querySelector<HTMLElement>(".topbar-tabs")!;
  const right = area.querySelector<HTMLElement>(".topbar-side")!;
  const fit = (): void => {
    const from = left.offsetWidth ? left.offsetLeft + left.offsetWidth + 6 : 13; // after the icons
    const to = right.offsetLeft - 6; // before the two buttons
    const width = Math.max(24, Math.min(130, to - from));
    bar.style.width = `${width}px`;
    bar.style.left = `${Math.max(from, Math.min((area.offsetWidth - width) / 2, to - width))}px`;
  };
  const watch = new ResizeObserver(fit); // the island or the icons changed size
  for (const part of [area, left, right]) watch.observe(part);
  applyPins();
}