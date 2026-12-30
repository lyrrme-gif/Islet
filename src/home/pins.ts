// pins.ts: the APPS Home widgets: your pinned apps as icons. "+" adds one, dragging one icon onto another makes a folder, a right click removes. The top search bar finds apps too.
import { invoke } from "@tauri-apps/api/core"; // Rust commands: list apps, get an icon, open
import type { Widget } from "./widgets"; // what a widget is

type App = { target: string; name: string };
type Pin = App & { apps?: App[] }; // a pin with "apps" is a folder

// Every installed app, asked once.
let installed: Promise<App[]> | null = null;
const allApps = (): Promise<App[]> => (installed ??= invoke<[string, string][]>("list_apps").then((list) => list.map(([name, target]) => ({ target, name }))).catch(() => { installed = null; return []; }));
// Icons are asked once each.
const icons = new Map<string, Promise<string | null>>();
function picture(app: App): HTMLElement {
  const face = document.createElement("i");
  face.textContent = app.name.charAt(0).toUpperCase(); // the first letter until the icon is here
  let icon = icons.get(app.target);
  if (!icon) icons.set(app.target, (icon = invoke<string | null>("shortcut_icon", { target: app.target }).catch(() => null)));
  void icon.then((src) => { if (src) face.replaceChildren(Object.assign(new Image(), { src, draggable: false })); });
  return face;
}
const open = (app: App): void => { invoke("shortcut_open", { target: app.target }).catch(() => {}); };

// One round-cornered button with the app's icon (and its name in lists).
export function appButton(app: App, named: boolean, press: () => void): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = named ? "tabfind-go pin-named" : "pin";
  button.title = app.name;
  button.append(picture(app));
  if (named) button.append(Object.assign(document.createElement("span"), { textContent: app.name }));
  button.addEventListener("click", press);
  return button;
}
// The installed apps whose name holds the words (for the top search bar).
export async function findApps(words: string): Promise<HTMLButtonElement[]> {
  return (await allApps()).filter((app) => app.name.toLowerCase().includes(words)).slice(0, 12).map((app) => appButton(app, true, () => open(app)));
}

// A sheet over the island's page: the app picker, or the inside of a folder.
let sheet: HTMLElement | null = null;
function closeSheet(): void { sheet?.remove(); sheet = null; delete document.getElementById("tab-area")?.dataset.finding; }
function openSheet(): HTMLElement {
  closeSheet();
  const area = document.getElementById("tab-area")!;
  area.dataset.finding = "on"; // hides the page behind
  sheet = document.createElement("div");
  sheet.className = "tabfind-panel";
  sheet.dataset.keepOpen = ""; // a press here must not close the island
  area.append(sheet);
  return sheet;
}
window.addEventListener("notch-mode-changed", closeSheet); // the island closed
window.addEventListener("tab-changed", closeSheet);
window.addEventListener("keydown", (e) => { if (e.key === "Escape") closeSheet(); });
// The first card of a sheet: back to the page.
function backCard(): HTMLButtonElement {
  const back = Object.assign(document.createElement("button"), { type: "button", className: "tabfind-go", textContent: "\u2190 Back" });
  back.addEventListener("click", closeSheet);
  return back;
}

// One Apps widget. Each has its own saved list.
function appsPins(id: string, label: string): Widget {
  const KEY = `islet-pins-${id}`;
  let box: HTMLElement;
  const load = (): Pin[] => { try { return JSON.parse(localStorage.getItem(KEY) ?? "[]"); } catch { return []; } };
  const save = (pins: Pin[]): void => {
    try { localStorage.setItem(KEY, JSON.stringify(pins)); } catch { /* blocked: not kept */ }
    paint();
  };

  // The picker: type to narrow the list, a press pins the app.
  function pick(): void {
    const panel = openSheet();
    const input = Object.assign(document.createElement("input"), { className: "pin-find", placeholder: "Find an app", spellcheck: false });
    const list = document.createElement("div");
    list.className = "pin-list";
    const show = async (): Promise<void> => {
      const words = input.value.trim().toLowerCase();
      const found = (await allApps()).filter((app) => app.name.toLowerCase().includes(words));
      list.replaceChildren(...found.slice(0, 60).map((app) => appButton(app, true, () => { save([...load(), app]); closeSheet(); })));
    };
    input.addEventListener("input", () => void show());
    panel.append(backCard(), input, list);
    input.focus();
    void show();
  }

  // Inside a folder: a press opens the app, a right click takes it out.
  function openFolder(index: number): void {
    const panel = openSheet();
    const apps = load()[index]?.apps ?? [];
    panel.append(backCard(), ...apps.map((app, n) => {
      const button = appButton(app, true, () => { closeSheet(); open(app); });
      button.addEventListener("contextmenu", (e) => {
        e.preventDefault();
        const pins = load();
        const rest = apps.filter((_, i) => i !== n);
        pins.splice(index, 1, ...(rest.length > 1 ? [{ ...pins[index], apps: rest }] : rest), app); // a folder of one is just an app again
        save(pins);
        closeSheet();
      });
      return button;
    }));
  }

  // Icon "from" was dropped on icon "to": put them in one folder.
  function group(from: number, to: number): void {
    const pins = load();
    const inside = (pin: Pin): App[] => pin.apps ?? [{ target: pin.target, name: pin.name }];
    pins[to] = { target: "", name: "Folder", apps: [...inside(pins[to]), ...inside(pins[from])] };
    pins.splice(from, 1);
    save(pins);
  }

  function paint(): void {
    const pins = load();
    const cells = pins.map((pin, index) => {
      let dragged = false; // a drag must not also count as a click
      const press = (): void => { if (dragged) return; if (pin.apps) openFolder(index); else open(pin); };
      const button = appButton(pin, false, press);
      if (pin.apps) {
        button.classList.add("pin-folder");
        button.replaceChildren(...pin.apps.slice(0, 9).map(picture)); // up to nine little icons
      }
      button.dataset.index = String(index);
      button.addEventListener("pointerdown", (e) => {
        dragged = false;
        if (e.button !== 0) return;
        window.addEventListener("pointerup", (up) => { // where was it let go?
          const over = document.elementFromPoint(up.clientX, up.clientY)?.closest<HTMLElement>(".pin[data-index]");
          if (!over || over === button || !box.contains(over)) return;
          dragged = true;
          group(index, Number(over.dataset.index));
        }, { once: true });
      });
      button.addEventListener("contextmenu", (e) => { e.preventDefault(); save(load().filter((_, i) => i !== index)); });
      return button;
    });
    const add = Object.assign(document.createElement("button"), { type: "button", className: "pin pin-add", textContent: "+", title: "Pin an app. Drag one icon onto another for a folder, right click removes." });
    add.addEventListener("click", pick);
    box.replaceChildren(...cells, add);
  }

  return {
    id, label,
    sizes: [{ id: "small", cols: 2, rows: 2 }, { id: "medium", cols: 3, rows: 2 }, { id: "big", cols: 4, rows: 2 }],
    limits: { minCols: 2, minRows: 1, maxCols: 5, maxRows: 2 },
    build: () => {
      box = document.createElement("div");
      box.className = "pins";
      box.dataset.keepOpen = "";
      paint();
      return box;
    },
  };
}

export const pinsWidget = appsPins("pins", "Apps");
export const pins2Widget = appsPins("pins2", "Apps 2");
