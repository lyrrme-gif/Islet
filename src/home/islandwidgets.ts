// islandwidgets.ts: the Top apps Home widget, and the small frame other widgets are made with.
// Call Rust commands.
import { invoke } from "@tauri-apps/api/core";
// What a widget is.
import type { Widget } from "./widgets";
import { readPrayers } from "../engineTools/prayer"; // where the prayer times come from
import { getSetting } from "../settingsStore"; // the city and the method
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

// ---- Prayer: the countdown to the next one over a line of the day, like its island card ----
let prayerBox: HTMLElement;
let prayers: Awaited<ReturnType<typeof readPrayers>> | null = null;
// Which settings the kept times were read with, when we last asked, and whether we are asking now.
let prayerFor = "";
let prayerAsked = 0;
let prayerBusy = false;
// Draw from the kept times; read them again when they are old or the settings changed.
function paintPrayer(): void {
  const wanted = `${getSetting("weatherCity")}|${getSetting("prayerMethod")}`;
  const old = !prayers || prayers.next.at <= Date.now() || wanted !== prayerFor;
  // Not more than once a minute for the same settings, so no connection does not mean a flood.
  if (old && !prayerBusy && (wanted !== prayerFor || Date.now() - prayerAsked > 60_000)) {
    prayerBusy = true;
    prayerAsked = Date.now();
    prayerFor = wanted;
    void readPrayers().then((read) => { prayers = read; }).catch(() => { prayers = null; }).finally(() => { prayerBusy = false; paintPrayer(); });
  }
  const find = (cls: string): HTMLElement => prayerBox.querySelector<HTMLElement>(cls)!;
  if (!prayers) {
    prayerBox.dataset.state = "empty"; // no name yet
    find(".wwx-temp").textContent = "\u2026";
    find(".wwx-city").textContent = prayerBusy ? "Getting the times" : "No times yet";
    return;
  }
  const { shown, next } = prayers;
  const at = shown.findIndex((p) => p.name === next.name);
  const seconds = Math.max(0, Math.round((next.at - Date.now()) / 1000));
  const hours = Math.floor(seconds / 3600);
  prayerBox.dataset.state = "ok"; // there are times
  prayerBox.dataset.night = String(at === 0 || at === 4); // waiting for Fajr or Isha: it is dark outside, so the moon
  find(".wwx-day").textContent = next.name; // where the weather says "Day"
  find(".wwx-temp").textContent = hours ? `${hours}h ${Math.floor(seconds / 60) % 60}m` : `${Math.floor(seconds / 60)} min`; // the time left, where the degrees are
  find(".wwx-cond").textContent = next.text; // the clock time of the prayer
}
// It is drawn like the Weather widget (weather.css), and has the same sizes.
export const prayerWidget: Widget = {
  ...widget("prayer", "Prayer", () => (prayerBox = el("div", "wwx wpr", `<i class="wwx-sun"></i><i class="wwx-hill"></i><div class="wwx-day"></div><div class="wwx-temp"></div><div class="wwx-cond"></div><div class="wwx-city"></div>`)), 1000, () => paintPrayer()),
  sizes: [{ id: "small", cols: 1, rows: 1 }, { id: "medium", cols: 2, rows: 2 }, { id: "big", cols: 3, rows: 2 }],
};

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
    row.style.setProperty("--part", `${(app.bytes / apps.memory[0].bytes) * 100}%`); // its share of the biggest one, for the fill behind the row
    showIcon(app.name, row.querySelector("i")!);
    return row;
  });
  appsBox.replaceChildren(...(rows.length ? rows : [el("span", "iw-sub", "All quiet")]));
}
export const appsWidget = widget("apps", "Top apps", () => (appsBox = el("div", "iw iw-apps", `<span class="iw-sub">Measuring\u2026</span>`)), 4000, () => void paintApps());
