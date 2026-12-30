// islandwidgets.ts: the Top apps Home widget, and the small frame other widgets are made with.
// Call Rust commands.
import { invoke } from "@tauri-apps/api/core";
// What a widget is.
import type { Widget } from "./widgets";
import { shrink } from "../appIcon"; // makes a small smooth copy of an icon

// One element with a class and some HTML of our own (never text from outside).
export function el(tag: string, cls: string, html = ""): HTMLElement {
  const made = document.createElement(tag);
  made.className = cls;
  made.innerHTML = html;
  return made;
}
// The three sizes all of these have, and a timer that only runs while Home is on screen.
export function widget(id: string, label: string, build: () => HTMLElement, every: number, beat: () => void): Widget {
  let timer = 0;
  return {
    id,
    label,
    build,
    sizes: [{ id: "small", cols: 1, rows: 1 }, { id: "medium", cols: 2, rows: 1 }, { id: "big", cols: 2, rows: 2 }],
    limits: { minCols: 1, minRows: 1, maxCols: 3, maxRows: 2 },
    setActive: (on) => {
      clearInterval(timer);
      if (!on) return;
      beat();
      timer = window.setInterval(beat, every);
    },
  };
}

// ---- Top apps: who holds the most memory (icon, name, size) ----
let appsBox: HTMLElement; // the tile
let appsBusy = false; // a reading is on its way
const appIcons = new Map<string, string>(); // name -> small icon (empty = none)
// Bytes in words: "2.32 GB" or "322 MB".
const size = (bytes: number): string => (bytes >= 1024 ** 3 ? `${(bytes / 1024 ** 3).toFixed(2)} GB` : `${Math.round(bytes / 1024 ** 2)} MB`);
// Ask Windows for a program's icon once, and put it in its square when it arrives.
function showIcon(name: string, box: HTMLElement): void {
  const known = appIcons.get(name); // asked before?
  const put = (source: string): void => { // fill the square
    if (!source) return; // no icon: the letter stays
    const picture = new Image(); // the icon
    picture.src = source;
    box.replaceChildren(picture); // instead of the letter
  };
  if (known !== undefined) return put(known);
  appIcons.set(name, ""); // asked: do not ask again
  invoke<string | null>("media_app_icon", { app: `${name}.exe` }) // found through the running program
    .then(async (source) => {
      if (!source) return; // Windows has none
      appIcons.set(name, await shrink(source, 16)); // smooth at 16 pixels
      put(appIcons.get(name)!); // show it
    })
    .catch(() => {}); // nothing in a plain browser
}
async function paintApps(): Promise<void> {
  if (appsBusy) return; // one reading at a time
  appsBusy = true;
  const apps = await invoke<{ memory: { name: string; bytes: number }[] }>("top_apps", { count: 6 }).catch(() => null);
  appsBusy = false;
  if (!apps) return; // Windows said nothing: keep the old list
  const rows = apps.memory.map((app) => {
    const row = el("div", "iw-app", "<i></i><span></span><b></b>"); // icon, name, size
    // Names come from other programs, so they are set as plain text.
    const name = app.name.charAt(0).toUpperCase() + app.name.slice(1); // "brave" -> "Brave"
    row.querySelector("i")!.textContent = name.charAt(0); // a letter until the icon arrives
    row.querySelector("span")!.textContent = name;
    row.querySelector("b")!.textContent = size(app.bytes);
    showIcon(app.name, row.querySelector("i")!);
    return row;
  });
  appsBox.replaceChildren(...(rows.length ? rows : [el("span", "iw-sub", "All quiet")]));
}
export const appsWidget = widget("apps", "Top apps", () => (appsBox = el("div", "iw iw-apps", `<span class="iw-sub">Measuring\u2026</span>`)), 4000, () => void paintApps());
