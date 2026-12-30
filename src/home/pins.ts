// pins.ts: your PINNED APPS. Search an app in the top bar, press the pin at its top left corner, and it sits under the Home widgets. Each one is a tile on Home (home.ts moves and groups them in edit mode), right click removes.
import { invoke } from "@tauri-apps/api/core"; // Rust commands: list apps, get an icon, open
import { shrink } from "../appIcon"; // makes a smooth copy of an icon at its exact size

type App = { target: string; name: string }; // one app: what to open and its name
export type Pin = App & { uid?: string; apps?: App[] }; // uid = the name of its tile; a pin with "apps" is a folder

const KEY = "islet-home-apps"; // where the pins are saved
export const APP_SIZE = 79; // one tile on Home, in pixels (same as pins.css): two on top of each other are as tall as a widget

// Every installed app, asked once.
let installed: Promise<App[]> | null = null;
const allApps = (): Promise<App[]> => (installed ??= invoke<[string, string][]>("list_apps").then((list) => list.map(([name, target]) => ({ target, name }))).catch(() => { installed = null; return []; }));
// Icons are asked once each.
const icons = new Map<string, Promise<string | null>>();
function picture(app: App, size: number): HTMLElement { // size = the pixels the icon covers
  const face = document.createElement("i"); // the icon's box
  face.textContent = app.name.charAt(0).toUpperCase(); // the first letter until the icon is here
  let icon = icons.get(app.target); // already asked?
  if (!icon) icons.set(app.target, (icon = invoke<string | null>("shortcut_icon", { target: app.target, large: true }).catch(() => null)));
  void icon.then(async (big) => { if (big) face.replaceChildren(Object.assign(new Image(), { src: await shrink(big, size), draggable: false })); }).catch(() => {}); // swap the letter for the icon, shrunk smoothly to its exact size
  return face;
}
const open = (app: App): void => { invoke("shortcut_open", { target: app.target }).catch(() => {}); }; // start the app

// One round-cornered button with the app's icon (and its name in lists).
function appButton(app: App, named: boolean, press: () => void, size = 42): HTMLButtonElement { // size = the icon's pixels
  const button = document.createElement("button");
  button.type = "button";
  button.className = named ? "tabfind-go pin-named" : "pin"; // a card in lists, a small plate in the row
  button.title = app.name; // the name on hover
  button.append(picture(app, named ? 30 : size)); // lists use a smaller icon
  if (named) button.append(Object.assign(document.createElement("span"), { textContent: app.name }));
  button.addEventListener("click", press);
  return button;
}

// The pins an earlier version kept in its two "Apps" widgets, so none is lost.
const old = (id: string): Pin[] => { try { return JSON.parse(localStorage.getItem(`islet-pins-${id}`) ?? "[]"); } catch { return []; } };
// A new tile name.
const newUid = (): string => Math.random().toString(36).slice(2, 9);
// Read the pins.
export function pinList(): Pin[] {
  try {
    const text = localStorage.getItem(KEY); // the saved list
    const list: Pin[] = text === null ? [...old("pins"), ...old("pins2")] : JSON.parse(text); // nothing saved yet: take the old ones
    if (list.every((pin) => pin.uid)) return list;
    for (const pin of list) pin.uid ??= newUid(); // pins from before had no tile name
    writePins(list, false);
    return list;
  } catch { return []; } // broken or blocked: empty
}
// Save the pins. tell = let Home draw again.
export function writePins(pins: Pin[], tell = true): void {
  try { localStorage.setItem(KEY, JSON.stringify(pins)); } catch { /* blocked: not kept */ }
  if (tell) window.dispatchEvent(new Event("home-apps-changed"));
}
// Is this app pinned (alone or inside a folder)?
const isPinnedApp = (app: App): boolean => pinList().some((pin) => (pin.apps ?? [pin]).some((a) => a.target === app.target));
// A folder with these apps: one app left is just an app again, none is nothing.
const folderOf = (pin: Pin, apps: App[]): Pin[] => (apps.length > 1 ? [{ ...pin, apps }] : apps.map((app) => ({ ...app, uid: pin.uid }))); // the last app keeps the folder's place
// Pin the app, or unpin it when it is already there.
function togglePin(app: App): void {
  if (!isPinnedApp(app)) return writePins([...pinList(), { ...app, uid: newUid() }]); // new: at the end
  writePins(pinList().flatMap((pin) => (pin.apps ? folderOf(pin, pin.apps.filter((a) => a.target !== app.target)) : pin.target === app.target ? [] : [pin])));
}

const PIN = `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 2.5h5l-.7 4 2.2 2.5h-8L6.2 6.5zM8 9v4.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" stroke-linecap="round"/></svg>`;

// One search result: the app's small icon, with the pin button on its top left corner.
function result(app: App): HTMLElement {
  const box = document.createElement("div");
  box.className = "pin-result";
  const pin = document.createElement("button");
  pin.type = "button";
  pin.className = "pin-toggle";
  pin.innerHTML = PIN;
  // Light the button when the app is pinned.
  const sync = (): void => {
    const on = isPinnedApp(app);
    pin.setAttribute("aria-pressed", String(on));
    pin.title = on ? "Unpin from Home" : "Pin to Home";
    pin.setAttribute("aria-label", pin.title);
  };
  pin.addEventListener("click", () => { togglePin(app); sync(); });
  sync();
  box.append(appButton(app, false, () => open(app)), pin); // the same small icon as on Home
  return box;
}
// The installed apps whose name holds the words (for the top search bar).
export async function findApps(words: string): Promise<HTMLElement[]> {
  const row = Object.assign(document.createElement("div"), { className: "pin-results" }); // one row of small icons
  row.append(...(await allApps()).filter((app) => app.name.toLowerCase().includes(words)).slice(0, 24).map(result));
  return row.childElementCount ? [row] : []; // nothing found: no empty row
}

// The popup of one folder, over the blurred island.
let sheet: HTMLElement | null = null;
function closeSheet(): void { if (!sheet) return; sheet.remove(); sheet = null; delete document.getElementById("tab-area")?.dataset.folder; } // the page gets sharp again
window.addEventListener("notch-mode-changed", closeSheet); // the island closed
window.addEventListener("tab-changed", closeSheet);
window.addEventListener("keydown", (e) => { if (e.key === "Escape") closeSheet(); });
window.addEventListener("focusin", (e) => { if (sheet && !sheet.contains(e.target as Node)) closeSheet(); }); // typing in the search bar leaves the folder

// Inside a folder: a press opens the app, a right click takes it out of the folder, a press beside the popup closes it.
function openFolder(index: number): void {
  closeSheet();
  const area = document.getElementById("tab-area")!;
  area.dataset.folder = "on"; // pins.css blurs the page behind
  sheet = document.createElement("div");
  sheet.className = "folder-sheet"; // covers the page
  sheet.dataset.keepOpen = ""; // a press here must not close the island
  sheet.addEventListener("click", (e) => { if (e.target === sheet) closeSheet(); }); // beside the popup
  const card = Object.assign(document.createElement("div"), { className: "folder-card" }); // the popup: icons only
  const apps = pinList()[index]?.apps ?? [];
  card.style.setProperty("--cols", String(Math.max(Math.min(apps.length, 4), Math.ceil(apps.length / 3)))); // up to four wide; never more than three rows
  card.append(...apps.map((app, n) => {
    const button = appButton(app, false, () => { closeSheet(); open(app); }, 36); // no name under it (it shows on hover)
    button.addEventListener("contextmenu", (e) => {
      e.preventDefault(); // no browser menu
      const pins = pinList();
      pins.splice(index, 1, ...folderOf(pins[index], apps.filter((_, i) => i !== n)), { ...app, uid: newUid() }); // out of the folder, on its own tile
      writePins(pins);
      closeSheet();
    });
    return button;
  }));
  sheet.append(card);
  area.append(sheet);
}

// Take one tile's pin away (an app or a whole folder).
export const unpin = (uid: string): void => writePins(pinList().filter((pin) => pin.uid !== uid), false);

// The tile "from" was dropped on the tile "to": put them in one folder, at the place of "to".
export function groupPins(from: string, to: string): void {
  const pins = pinList();
  const moved = pins.find((pin) => pin.uid === from);
  const target = pins.find((pin) => pin.uid === to);
  if (!moved || !target) return;
  const inside = (pin: Pin): App[] => pin.apps ?? [{ target: pin.target, name: pin.name }];
  Object.assign(target, { target: "", name: "Folder", apps: [...inside(target), ...inside(moved)] });
  writePins(pins.filter((pin) => pin !== moved), false);
}

// Draw one pin into its tile's box.
export function paintPin(box: HTMLElement, pin: Pin): void {
  const look = JSON.stringify(pin); // what is drawn now
  if (box.dataset.pin === look) return; // nothing changed
  box.dataset.pin = look;
  const button = appButton(pin, false, () => { if (pin.apps) openFolder(pinList().findIndex((p) => p.uid === pin.uid)); else open(pin); }, 67); // 67 = the tile without its padding
  if (pin.apps) {
    button.classList.add("pin-folder");
    const many = pin.apps.length > 4; // five or more need three columns
    button.classList.toggle("pin-many", many); // pins.css draws the smaller grid
    button.replaceChildren(...pin.apps.slice(0, 9).map((app) => picture(app, many ? 19 : 30))); // up to nine little icons
  }
  button.addEventListener("contextmenu", (e) => { e.preventDefault(); unpin(pin.uid!); window.dispatchEvent(new Event("home-apps-changed")); });
  box.replaceChildren(button);
}
