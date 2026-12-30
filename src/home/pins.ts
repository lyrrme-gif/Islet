// pins.ts: your PINNED APPS. Search an app in the top bar, press the pin at its top left corner, and it sits under the Home widgets. Each one is a tile on Home (home.ts moves and groups them in edit mode), right click removes.
import { invoke } from "@tauri-apps/api/core"; // Rust commands: list apps, get an icon, open
import { shrink } from "../appIcon"; // makes a smooth copy of an icon at its exact size

type App = { target: string; name: string }; // one app: what to open and its name
export type Pin = App & { uid?: string; apps?: App[] }; // uid = the name of its tile; a pin with "apps" is a folder

const KEY = "islet-home-apps"; // where the pins are saved
export const APP_SIZE = 64; // one tile on Home, in pixels (same as pins.css): two on top of each other are as tall as a widget

// Every installed app, asked once.
let installed: Promise<App[]> | null = null;
const allApps = (): Promise<App[]> => (installed ??= invoke<[string, string][]>("list_apps").then((list) => list.map(([name, target]) => ({ target, name }))).catch(() => { installed = null; return []; }));
// Only a few icons are fetched at the same time, so the island stays smooth.
let running = 0;
const waiting: (() => void)[] = [];
const queued = <T>(job: () => Promise<T>): Promise<T> => new Promise((done) => {
  const start = (): void => { running++; void job().then(done).finally(() => { running--; waiting.shift()?.(); }); }; // finished: the next one starts
  if (running < 4) start(); else waiting.push(start);
});
// Icons are asked once each.
const icons = new Map<string, Promise<string | null>>();
function picture(app: App, size: number): HTMLElement { // size = the pixels the icon covers
  const face = document.createElement("i"); // the icon's box
  face.textContent = app.name.charAt(0).toUpperCase(); // the first letter until the icon is here
  const large = size > 48; // only the big Home tile needs the 256 pixel picture; the small one is much quicker
  const key = `${app.target}|${large}`;
  let icon = icons.get(key); // already asked?
  if (!icon) icons.set(key, (icon = queued(() => invoke<string | null>("shortcut_icon", { target: app.target, large })).catch(() => null)));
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
let ghost: HTMLElement | null = null; // the icon following the pointer while an app is dragged
let dropAt: { uid: string; x: number; y: number } | null = null; // where a dragged-out app was let go (screen pixels)
// Home asks once where to put that app.
export function takeDrop(uid: string): { x: number; y: number } | null { const at = dropAt?.uid === uid ? dropAt : null; if (at) dropAt = null; return at; }
// Press and drag an icon: let go outside the popup = it leaves the folder; inside = nothing happens.
function dragOut(button: HTMLElement, card: HTMLElement, out: (x: number, y: number) => void): void {
  let start: { x: number; y: number } | null = null; // where the press began
  let dragged = false; // moved far enough to be a drag, not a click
  const outside = (e: PointerEvent): boolean => { const r = card.getBoundingClientRect(); return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom; };
  const stop = (): void => { start = null; ghost?.remove(); ghost = null; button.style.opacity = ""; card.style.opacity = ""; if (sheet) document.getElementById("tab-area")!.dataset.folder = "on"; };
  button.addEventListener("pointerdown", (e) => { if (e.button !== 0) return; start = { x: e.clientX, y: e.clientY }; dragged = false; button.setPointerCapture(e.pointerId); });
  button.addEventListener("pointermove", (e) => {
    if (!start || (!dragged && Math.hypot(e.clientX - start.x, e.clientY - start.y) < 6)) return; // a small shake is still a click
    dragged = true;
    if (!ghost) { // the first real move: make the copy that follows
      ghost = button.cloneNode(true) as HTMLElement;
      ghost.classList.add("folder-ghost");
      document.body.append(ghost);
      button.style.opacity = "0"; // its place looks empty
    }
    ghost.style.left = `${e.clientX}px`;
    ghost.style.top = `${e.clientY}px`;
    const away = outside(e); // over Home: show it sharp, so you see where the app will land
    card.style.opacity = away ? "0" : "";
    const area = document.getElementById("tab-area")!;
    if (away) delete area.dataset.folder; else area.dataset.folder = "on";
  });
  button.addEventListener("pointerup", (e) => { const away = dragged && outside(e); stop(); if (away) out(e.clientX, e.clientY); });
  button.addEventListener("pointercancel", stop); // Windows took the pointer: nothing changes
  button.addEventListener("click", (e) => { if (dragged) e.stopImmediatePropagation(); }, true); // a drag must not open the app
}
let flyFrom = { x: 0, y: 0 }; // from the middle of the island to the folder's tile: the popup grows out of it and shrinks back
const SMALL = (): Keyframe => ({ transform: `translate(${flyFrom.x}px, ${flyFrom.y}px) scale(0.3)`, opacity: 0 }); // the popup, folded into its tile
const FULL: Keyframe = { transform: "none", opacity: 1 }; // the popup, open
// Fade the blur of the page behind in (soft = true) or out.
function blurPage(area: HTMLElement, soft: boolean): void {
  const sharp = { filter: "blur(0px) brightness(1)" };
  const blurred = { filter: "blur(9px) brightness(0.7)" }; // the same as in pins.css
  for (const part of area.querySelectorAll(":scope > :not(.folder-sheet)")) part.animate(soft ? [sharp, blurred] : [blurred, sharp], { duration: soft ? 240 : 170, easing: "ease-out" });
}
function closeSheet(): void {
  ghost?.remove();
  ghost = null;
  if (!sheet) return;
  const leaving = sheet; // it stays on screen while it shrinks
  sheet = null;
  leaving.style.pointerEvents = "none"; // presses already go to the page
  const area = document.getElementById("tab-area")!;
  if ("folder" in area.dataset) { delete area.dataset.folder; blurPage(area, false); } // the page gets sharp again
  leaving.firstElementChild!.animate([FULL, SMALL()], { duration: 170, easing: "cubic-bezier(0.4, 0, 1, 1)", fill: "forwards" }).finished.finally(() => leaving.remove());
}
window.addEventListener("notch-mode-changed", closeSheet); // the island closed
window.addEventListener("tab-changed", closeSheet);
window.addEventListener("keydown", (e) => { if (e.key === "Escape") closeSheet(); });
window.addEventListener("focusin", (e) => { if (sheet && !sheet.contains(e.target as Node)) closeSheet(); }); // typing in the search bar leaves the folder

// Inside a folder: a press opens the app, dragging it out (or a right click) takes it out of the folder, a press beside the popup closes it.
function openFolder(index: number, tile: HTMLElement): void {
  closeSheet();
  const area = document.getElementById("tab-area")!;
  area.dataset.folder = "on"; // pins.css blurs the page behind
  sheet = document.createElement("div");
  sheet.className = "folder-sheet"; // covers the page
  sheet.dataset.keepOpen = ""; // a press here must not close the island
  sheet.addEventListener("click", (e) => { if (e.target === sheet) closeSheet(); }); // beside the popup
  const card = Object.assign(document.createElement("div"), { className: "folder-card" }); // the popup: icons only
  const apps = pinList()[index]?.apps ?? [];
  card.style.setProperty("--cols", String(Math.max(Math.min(apps.length, 6), Math.min(8, Math.ceil(apps.length / 2))))); // wider before taller: six in a row, then two rows up to eight wide
  card.append(...apps.map((app, n) => {
    const button = appButton(app, false, () => { closeSheet(); open(app); }, 36); // no name under it (it shows on hover)
    const leave = (x?: number, y?: number): void => { // out of the folder, on its own tile
      const pins = pinList();
      const uid = newUid(); // the new tile's name
      if (x !== undefined && y !== undefined) dropAt = { uid, x, y }; // dragged: Home puts it there
      pins.splice(index, 1, ...folderOf(pins[index], apps.filter((_, i) => i !== n)), { ...app, uid });
      if (x !== undefined) delete area.dataset.folder; // dragged out: the page is already sharp
      closeSheet();
      writePins(pins);
    };
    button.addEventListener("contextmenu", (e) => { e.preventDefault(); leave(); }); // no browser menu
    dragOut(button, card, leave);
    return button;
  }));
  sheet.append(card);
  area.append(sheet);
  // Grow out of the tile that was pressed.
  const from = tile.getBoundingClientRect();
  const to = card.getBoundingClientRect();
  flyFrom = { x: from.x + from.width / 2 - to.x - to.width / 2, y: from.y + from.height / 2 - to.y - to.height / 2 };
  card.animate([SMALL(), FULL], { duration: 240, easing: "cubic-bezier(0.22, 1, 0.36, 1)" });
  blurPage(area, true);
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
  const button = appButton(pin, false, () => { if (pin.apps) openFolder(pinList().findIndex((p) => p.uid === pin.uid), button); else open(pin); }, 52); // 52 = the tile without its padding
  if (pin.apps) {
    button.classList.add("pin-folder");
    const many = pin.apps.length > 4; // five or more need three columns
    button.classList.toggle("pin-many", many); // pins.css draws the smaller grid
    button.replaceChildren(...pin.apps.slice(0, 9).map((app) => picture(app, many ? 14 : 23))); // up to nine little icons
  }
  button.addEventListener("contextmenu", (e) => { e.preventDefault(); unpin(pin.uid!); window.dispatchEvent(new Event("home-apps-changed")); });
  box.replaceChildren(button);
}
