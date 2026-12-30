// pins.ts: your PINNED APPS. Search an app in the top bar, press the pin at its top left corner, and it sits under the Home widgets. Drag one icon onto another for a folder, right click removes.
import { invoke } from "@tauri-apps/api/core"; // Rust commands: list apps, get an icon, open

type App = { target: string; name: string }; // one app: what to open and its name
type Pin = App & { apps?: App[] }; // a pin with "apps" is a folder

const KEY = "islet-home-apps"; // where the pins are saved
const SIZE = 38; // one icon, in pixels (same as pins.css)
const SPACE = 6; // the gap between icons (same as pins.css)

// Every installed app, asked once.
let installed: Promise<App[]> | null = null;
const allApps = (): Promise<App[]> => (installed ??= invoke<[string, string][]>("list_apps").then((list) => list.map(([name, target]) => ({ target, name }))).catch(() => { installed = null; return []; }));
// Icons are asked once each.
const icons = new Map<string, Promise<string | null>>();
function picture(app: App): HTMLElement {
  const face = document.createElement("i"); // the icon's box
  face.textContent = app.name.charAt(0).toUpperCase(); // the first letter until the icon is here
  let icon = icons.get(app.target); // already asked?
  if (!icon) icons.set(app.target, (icon = invoke<string | null>("shortcut_icon", { target: app.target }).catch(() => null)));
  void icon.then((src) => { if (src) face.replaceChildren(Object.assign(new Image(), { src, draggable: false })); }); // swap the letter for the icon
  return face;
}
const open = (app: App): void => { invoke("shortcut_open", { target: app.target }).catch(() => {}); }; // start the app

// One round-cornered button with the app's icon (and its name in lists).
function appButton(app: App, named: boolean, press: () => void): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = named ? "tabfind-go pin-named" : "pin"; // a card in lists, a small plate in the row
  button.title = app.name; // the name on hover
  button.append(picture(app));
  if (named) button.append(Object.assign(document.createElement("span"), { textContent: app.name }));
  button.addEventListener("click", press);
  return button;
}

// The pins an earlier version kept in its two "Apps" widgets, so none is lost.
const old = (id: string): Pin[] => { try { return JSON.parse(localStorage.getItem(`islet-pins-${id}`) ?? "[]"); } catch { return []; } };
// Read the pins.
function load(): Pin[] {
  try {
    const text = localStorage.getItem(KEY); // the saved list
    return text === null ? [...old("pins"), ...old("pins2")] : JSON.parse(text); // nothing saved yet: take the old ones
  } catch { return []; } // broken or blocked: empty
}
// Save the pins and tell Home to draw again.
function save(pins: Pin[]): void {
  try { localStorage.setItem(KEY, JSON.stringify(pins)); } catch { /* blocked: not kept */ }
  window.dispatchEvent(new Event("home-apps-changed"));
}
// Is this app pinned (alone or inside a folder)?
const isPinnedApp = (app: App): boolean => load().some((pin) => (pin.apps ?? [pin]).some((a) => a.target === app.target));
// A folder with these apps: one app left is just an app again, none is nothing.
const folderOf = (pin: Pin, apps: App[]): Pin[] => (apps.length > 1 ? [{ ...pin, apps }] : apps);
// Pin the app, or unpin it when it is already there.
function togglePin(app: App): void {
  if (!isPinnedApp(app)) return save([...load(), app]); // new: at the end
  save(load().flatMap((pin) => (pin.apps ? folderOf(pin, pin.apps.filter((a) => a.target !== app.target)) : pin.target === app.target ? [] : [pin])));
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

// A sheet over the island's page: the inside of a folder.
let sheet: HTMLElement | null = null;
function closeSheet(): void { if (!sheet) return; sheet.remove(); sheet = null; delete document.getElementById("tab-area")?.dataset.finding; } // no folder open: leave the search alone
window.addEventListener("notch-mode-changed", closeSheet); // the island closed
window.addEventListener("tab-changed", closeSheet);
window.addEventListener("keydown", (e) => { if (e.key === "Escape") closeSheet(); });

// Inside a folder: a press opens the app, a right click takes it out of the folder.
function openFolder(index: number): void {
  closeSheet();
  const area = document.getElementById("tab-area")!;
  area.dataset.finding = "on"; // hides the page behind
  sheet = document.createElement("div");
  sheet.className = "tabfind-panel";
  sheet.dataset.keepOpen = ""; // a press here must not close the island
  const back = Object.assign(document.createElement("button"), { type: "button", className: "tabfind-go", textContent: "\u2190 Back" });
  back.addEventListener("click", closeSheet);
  const apps = load()[index]?.apps ?? [];
  sheet.append(back, ...apps.map((app, n) => {
    const button = appButton(app, true, () => { closeSheet(); open(app); });
    button.addEventListener("contextmenu", (e) => {
      e.preventDefault(); // no browser menu
      const pins = load();
      pins.splice(index, 1, ...folderOf(pins[index], apps.filter((_, i) => i !== n)), app); // out of the folder, next to it
      save(pins);
      closeSheet();
    });
    return button;
  }));
  area.append(sheet);
}

// Icon "from" was dropped on icon "to": put them in one folder.
function group(from: number, to: number): void {
  const pins = load();
  const inside = (pin: Pin): App[] => pin.apps ?? [{ target: pin.target, name: pin.name }];
  pins[to] = { target: "", name: "Folder", apps: [...inside(pins[to]), ...inside(pins[from])] };
  pins.splice(from, 1);
  save(pins);
}

// Follow one press on an icon: moved far enough = a drag, and dropping it on another icon makes a folder.
function drag(row: HTMLElement, button: HTMLButtonElement, start: PointerEvent): void {
  let over: HTMLElement | null = null; // the icon under the pointer
  delete button.dataset.drag;
  const move = (e: PointerEvent): void => {
    if (Math.hypot(e.clientX - start.clientX, e.clientY - start.clientY) < 6 && !button.dataset.drag) return; // still just a press
    button.dataset.drag = "on"; // faded while dragged
    const found = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>(".pin") ?? null;
    if (over) delete over.dataset.over; // the last one is not the target any more
    over = found && found !== button && row.contains(found) ? found : null;
    if (over) over.dataset.over = "on"; // ringed: letting go here groups them
  };
  const end = (e: PointerEvent): void => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", end);
    if (over && e.type === "pointerup") return group(Number(button.dataset.index), Number(over.dataset.index));
    if (over) delete over.dataset.over;
    setTimeout(() => delete button.dataset.drag); // after the click event, so a drag does not open the app
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", end);
}

// Draw the pinned apps into the row. width = the room there is. Gives back the row's height (0 = nothing pinned).
export function paintApps(row: HTMLElement, width: number): number {
  const pins = load();
  row.replaceChildren(...pins.map((pin, index) => {
    const button = appButton(pin, false, () => { if (button.dataset.drag) return; if (pin.apps) openFolder(index); else open(pin); });
    if (pin.apps) {
      button.classList.add("pin-folder");
      button.replaceChildren(...pin.apps.slice(0, 9).map(picture)); // up to nine little icons
    }
    button.dataset.index = String(index);
    button.addEventListener("pointerdown", (e) => { if (e.button === 0) drag(row, button, e); });
    button.addEventListener("contextmenu", (e) => { e.preventDefault(); save(load().filter((_, i) => i !== index)); });
    return button;
  }));
  const perLine = Math.max(1, Math.floor((width + SPACE) / (SIZE + SPACE))); // icons in one line
  const lines = Math.min(2, Math.ceil(pins.length / perLine)); // more than two lines scroll
  const height = lines ? lines * (SIZE + SPACE) - SPACE : 0;
  row.style.height = `${height}px`;
  return height;
}
