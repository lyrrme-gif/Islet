// islandwidgets.ts: the Top apps Home widget, and the small frame other widgets are made with.
// Call Rust commands.
import { invoke } from "@tauri-apps/api/core";
// What a widget is.
import type { Widget } from "./widgets";
import { readPrayers } from "../engineTools/prayer"; // where the prayer times come from
import { SKIES } from "../engineTools/views"; // the sky colour of each prayer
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
    find(".iw-count").textContent = "\u2026";
    find(".iw-sub").textContent = prayerBusy ? "Getting the times" : "No times yet";
    return;
  }
  const { shown, next } = prayers;
  const at = shown.findIndex((p) => p.name === next.name);
  const seconds = Math.max(0, Math.round((next.at - Date.now()) / 1000));
  const hours = Math.floor(seconds / 3600);
  // Minutes of the day from "HH:MM", to know how long the whole wait is.
  const minutes = (text: string): number => Number(text.slice(0, 2)) * 60 + Number(text.slice(3, 5));
  const whole = ((minutes(next.text) - minutes(shown[(at + 4) % 5].text) + 1440) % 1440) * 60;
  prayerBox.style.setProperty("--sky", SKIES[at]);
  // The part of the wait that has passed, and from it the place of the light on the line.
  const part = Math.max(0, Math.min(1, 1 - seconds / whole));
  const from = at === 0 ? 0 : (at - 0.5) * 20;
  prayerBox.style.setProperty("--now", `${from + ((at + 0.5) * 20 - from) * part}%`);
  find(".iw-count").textContent = hours ? `${hours}h ${Math.floor(seconds / 60) % 60}m` : `${Math.floor(seconds / 60)} min`;
  find(".iw-sub").textContent = `${next.name} ${next.text}`;
  // One dot per prayer: past ones dim, the next one glows.
  prayerBox.querySelectorAll<HTMLElement>(".iw-dots i").forEach((dot, i) => {
    dot.style.setProperty("--sky", SKIES[i]);
    dot.className = i === at ? "next" : i < at ? "past" : "";
  });
}
export const prayerWidget = widget("prayer", "Prayer", () => (prayerBox = el("div", "iw iw-prayer", `<strong class="iw-count">\u2026</strong><span class="iw-sub"></span><div class="iw-line"><i class="iw-lit"></i><i class="iw-orb"></i></div><div class="iw-dots"><i></i><i></i><i></i><i></i><i></i></div>`)), 1000, () => paintPrayer());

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
