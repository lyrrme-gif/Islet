// tabsearch.ts: the SEARCH pill in the middle of the top bar. It opens a panel with every tab: type to filter, press one to open it, press its pin to keep its icon at the top left.
import type { Tab } from "./tabs"; // what a tab is

const KEY = "islet.unpinnedTabs"; // the tabs that are NOT pinned (so a new tab starts pinned)

const SEARCH = `<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.2" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="m10.2 10.2 3 3" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>`;
const PIN = `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 2.5h5l-.7 4 2.2 2.500h-8L6.2 6.500zM8 9v4.500" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" stroke-linecap="round"/></svg>`;

// The saved list of unpinned tab ids.
function unpinned(): string[] {
  try { return JSON.parse(localStorage.getItem(KEY) ?? "[]"); } catch { return []; } // broken or blocked: all pinned
}

// Build the pill and the panel. isOn = the tab is switched on in Settings, open = go to a tab, changed = the top left icons changed.
export function initTabSearch(area: HTMLElement, tabs: Tab[], buttons: Map<string, HTMLButtonElement>, isOn: (id: string) => boolean, open: (id: string) => void, changed: () => void): void {
  const bar = document.createElement("label"); // the pill: a press anywhere on it starts typing
  bar.className = "tabfind";
  bar.dataset.keepOpen = ""; // a press here must not close the island
  bar.innerHTML = `${SEARCH}<input type="text" placeholder="Search" aria-label="Search tabs" spellcheck="false">`;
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
  // Draw the tabs whose name holds the typed words.
  const paint = (): void => {
    const words = input.value.trim().toLowerCase();
    const found = tabs.filter((tab) => isOn(tab.id) && tab.label.toLowerCase().includes(words));
    const off = unpinned();
    panel.replaceChildren(...found.map((tab) => {
      const card = document.createElement("div"); // one tab: the big button and the pin
      card.className = "tabfind-card";
      const pinned = !off.includes(tab.id);
      card.innerHTML = `<button type="button" class="tabfind-go">${tab.icon}<span></span></button><button type="button" class="tabfind-pin" aria-pressed="${pinned}" title="${pinned ? "Unpin" : "Pin"}">${PIN}</button>`;
      card.querySelector("span")!.textContent = tab.label;
      card.querySelector(".tabfind-go")!.addEventListener("click", () => { close(); open(tab.id); });
      card.querySelector(".tabfind-pin")!.addEventListener("click", (event) => {
        event.stopPropagation(); // the card is redrawn, so nobody above may react to it
        const next = pinned ? [...off, tab.id] : off.filter((id) => id !== tab.id); // flip it
        try { localStorage.setItem(KEY, JSON.stringify(next)); } catch { /* blocked: the pin is not kept */ }
        applyPins();
        paint();
      });
      return card;
    }));
    if (!found.length) panel.textContent = "No tab has that name";
  };
  // Show the panel over the page.
  const show = (): void => { panel.hidden = false; area.dataset.finding = "on"; paint(); };
  // Put everything back.
  const close = (): void => { panel.hidden = true; delete area.dataset.finding; input.value = ""; input.blur(); };

  input.addEventListener("focus", show);
  input.addEventListener("input", show);
  input.addEventListener("keydown", (event) => {
    if (event.key === "Escape") close();
    if (event.key === "Enter") panel.querySelector<HTMLButtonElement>(".tabfind-go")?.click(); // the first one found
  });
  // A press anywhere else closes the panel.
  window.addEventListener("pointerdown", (event) => { if (!panel.hidden && !bar.contains(event.target as Node) && !panel.contains(event.target as Node)) close(); });
  window.addEventListener("tab-changed", close);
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