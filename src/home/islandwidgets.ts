// islandwidgets.ts: three Home widgets that go with the newest island cards: Prayer, Network speed, Top apps.
// Call Rust commands.
import { invoke } from "@tauri-apps/api/core";
// What a widget is.
import type { Widget } from "./widgets";
// Where the prayer times come from.
import { readPrayers } from "../engineTools/prayer";
// The sky colours, the water wave, the speed words and the app lists' type, shared with the island cards.
import { SKIES, speedText, type TopApps } from "../engineTools/views";
// The settings.
import { getSetting } from "../settingsStore";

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

// ---- Network: what flows now, as two glowing lines ----
let netBox: HTMLElement;
// The last 30 readings, and the counters of the reading before.
const down: number[] = new Array(30).fill(0);
const up: number[] = new Array(30).fill(0);
let before: [number, number, number] | null = null;
async function paintNet(): Promise<void> {
  const read = await invoke<[number, number]>("net_bytes").catch(() => null);
  if (!read) return;
  const now = performance.now();
  // A gap (Home was closed) would give a wrong average: start again from this reading.
  if (before && now - before[2] < 3000) {
    const seconds = (now - before[2]) / 1000;
    down.push(Math.max(0, read[0] - before[0]) / seconds);
    up.push(Math.max(0, read[1] - before[1]) / seconds);
    down.shift();
    up.shift();
  }
  before = [read[0], read[1], now];
  // Both lines share one scale.
  const top = Math.max(10_000, ...down, ...up);
  [down, up].forEach((list, i) => {
    const line = list.map((v, x) => `${x * 10},${38 - (v / top) * 36}`).join(" ");
    netBox.querySelectorAll("polyline")[i].setAttribute("points", line);
    netBox.querySelectorAll("b")[i].textContent = speedText(list[29]);
  });
}
export const networkWidget = widget("network", "Network", () => (netBox = el("div", "iw iw-net", `<div class="iw-row down"><span>\u2193</span><b>\u2026</b></div><div class="iw-row up"><span>\u2191</span><b>\u2026</b></div><svg viewBox="0 0 290 40" preserveAspectRatio="none"><polyline class="down"/><polyline class="up"/></svg>`)), 1000, () => void paintNet());

// ---- Top apps: who uses the processor most ----
let appsBox: HTMLElement;
let appsBusy = false;
async function paintApps(): Promise<void> {
  if (appsBusy) return;
  appsBusy = true;
  const apps = await invoke<TopApps>("top_apps", { count: 4 }).catch(() => null);
  appsBusy = false;
  if (!apps) return;
  // Names come from other programs, so they are set as plain text.
  const toRow = (app: { name: string; percent: number }): HTMLElement => {
    const row = el("div", "iw-app", "<span></span><b></b>");
    row.querySelector("span")!.textContent = app.name;
    row.querySelector("b")!.textContent = `${Math.round(app.percent)}%`;
    row.style.setProperty("--part", `${Math.max(6, app.percent)}%`);
    return row;
  };
  const rows = apps.cpu.slice(0, 4).map(toRow);
  // The graphics chip, as on the card (only a tall tile shows it).
  const gpu = apps.gpu.slice(0, 3).map(toRow);
  if (gpu.length) gpu.unshift(el("span", "iw-sub", "Graphics"));
  for (const row of gpu) row.classList.add("iw-gpu");
  appsBox.replaceChildren(...(rows.length ? rows : [el("span", "iw-sub", "All quiet")]), ...gpu);
}
export const appsWidget = widget("apps", "Top apps", () => (appsBox = el("div", "iw iw-apps", `<span class="iw-sub">Measuring\u2026</span>`)), 4000, () => void paintApps());