// views.ts (engine tools): THE ISLAND HUB. One wide card with a header (day ring, date, time) and pages: Today (weather + prayer), System (processor, memory, disks, battery), Network, Apps. Arrows and dots flip pages. Lists and sums use the same header.

// The island manager, the settings, and calling Rust.
import { registerActivity, showActivity, endActivity } from "../activities";
import { getSetting } from "../settingsStore";
import { invoke } from "@tauri-apps/api/core";

// What the tools hand over.
export type Numbers = { cpu: number; ramUsed: number; ramTotal: number; uptimeMin: number; drives: { name: string; used: number; total: number }[]; battery: { percent: number; plugged: boolean; minutes: number | null } | null };
export type ViewHour = { label: string; icon: string; temp: string };
export type TopApps = { cpu: { name: string; percent: number }[]; gpu: { name: string; percent: number }[] };
type Weather = { city: string; temp: string; condition: string; icon: string; range: string; hours: ViewHour[] };
type Prayer = { city: string; times: { name: string; text: string }[]; next: { name: string; text: string; at: number } };

// The pages that can be flipped through.
const PAGES = ["today", "system", "network", "apps"] as const;
type Page = (typeof PAGES)[number] | "plain";
const TITLES: Record<Page, string> = { today: "Today", system: "System", network: "Network", apps: "Apps", plain: "" };

// The newest facts of each kind.
const data: { weather?: Weather; prayer?: Prayer; system?: Numbers; apps?: TopApps } = {};
// The last 30 network speeds (bytes per second).
// When weather and prayer were last fetched.
const born = { weather: 0, prayer: 0 };
const down: number[] = new Array(30).fill(0);
const up: number[] = new Array(30).fill(0);
let counters: [number, number, number] | null = null;
// Weather and prayer are fetched by their own files; they leave a fetcher here.
const loaders: Partial<Record<"weather" | "prayer", () => unknown>> = {};
export const setLoader = (key: "weather" | "prayer", load: () => unknown): void => void (loaders[key] = load);

// A new element with a class and, maybe, words.
function el(tag: string, cls: string, ...inside: (Node | string)[]): HTMLElement {
  const made = document.createElement(tag);
  made.className = cls;
  made.append(...inside);
  return made;
}
// An element holding a drawing.
function art(cls: string, svg: string): HTMLElement {
  const made = el("i", cls);
  made.innerHTML = svg;
  return made;
}
// A button that does not let its click reach the island.
function button(cls: string, label: string, words: string, act: () => void): HTMLElement {
  const made = el("button", cls, words);
  made.setAttribute("aria-label", label);
  made.addEventListener("click", (event) => {
    event.stopPropagation();
    act();
  });
  return made;
}

// The card and what it shows now.
const box = document.createElement("div");
box.id = "voice-view";
box.setAttribute("data-keep-open", "");
box.addEventListener("click", (event) => event.stopPropagation());
let page: Page = "today";
let title = "";
let plain: HTMLElement[] = [];
let height = 262;
let timer = 0;
let hovered = false;
const stop = (): void => window.clearInterval(timer);
registerActivity({ id: "voice-view", priority: 11, waits: true, ms: 12000, element: box, size: () => ({ width: page === "plain" ? 440 : 640, height }), onEnd: () => { stop(); hovered = false; } });

// Are the views switched on?
export const viewsOn = (): boolean => getSetting("voiceViews") !== "off";

// How long the card stays once the cursor is not on it.
const stay = (): number => Number(getSetting(page === "network" ? "netViewSeconds" : "voiceViewSeconds")) * 1000;
// It does not leave while the cursor rests on it.
box.addEventListener("mouseenter", () => { hovered = true; showActivity("voice-view", null); });
box.addEventListener("mouseleave", () => { if (hovered) { hovered = false; showActivity("voice-view", stay()); } });

// The header: page name, the day as a ring that fills from midnight to midnight, date and time, close.
function header(): HTMLElement {
  const now = new Date();
  const part = ((now.getHours() * 60 + now.getMinutes()) / 1440) * 100;
  const ring = art("hub-day", `<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><circle class="on" cx="12" cy="12" r="9" pathLength="100" stroke-dasharray="${part} 100"/></svg>`);
  const date = now.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" }).replace(",", "");
  const clock = now.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  return el("div", "hub-head", el("b", "hub-title", title), el("div", "hub-now", ring, el("span", "", date), el("b", "", clock)), button("hub-close", "Close", "\u00d7", () => { hovered = false; endActivity("voice-view"); }));
}

// A ring filled to "percent" with the number inside.
function gauge(name: string, percent: number, note: string): HTMLElement {
  const ring = art("hub-ring", `<svg viewBox="0 0 80 80"><circle cx="40" cy="40" r="34"/><circle class="on" cx="40" cy="40" r="34" pathLength="100" stroke-dasharray="${Math.min(100, percent)} 100"/></svg>`);
  return el("div", `hub-tile hub-gauge hub-${name.toLowerCase()}`, el("b", "", name), el("div", "hub-dial", ring, el("strong", "", `${percent}%`)), el("small", "", note));
}

// The weather tile: a sky.
function weatherTile(): HTMLElement {
  const w = data.weather;
  if (!w) return el("div", "hub-tile hub-sky", el("small", "", "Getting the weather\u2026"));
  const hours = el("div", "hub-hours", ...w.hours.slice(0, 5).map((h) => el("div", "", el("small", "", h.label), art("hub-icon", h.icon), el("b", "", h.temp))));
  return el("div", "hub-tile hub-sky", el("div", "hub-line", el("div", "", el("b", "", w.city), el("small", "", `${w.condition}, ${w.range}`)), art("hub-icon big", w.icon)), el("strong", "hub-temp", w.temp), hours);
}

// The prayer tile: the next one, the countdown, and the five along a line.
function prayerTile(): HTMLElement {
  const p = data.prayer;
  if (!p) return el("div", "hub-tile hub-pray", el("small", "", "Getting the prayer times\u2026"));
  const at = p.times.findIndex((t) => t.name === p.next.name);
  const row = el("div", "hub-times", ...p.times.map((t, i) => el("div", i === at ? "next" : i < at ? "past" : "", el("i", ""), el("small", "", t.name), el("b", "", t.text))));
  return el("div", "hub-tile hub-pray", el("div", "hub-line", el("b", "", `${p.next.name} at ${p.next.text}`), el("small", "", p.city)), el("strong", "hub-count"), row);
}

// A graph tile: the number now, the peak, and a filled line.
function graph(cls: string, name: string, list: number[]): HTMLElement {
  const top = Math.max(10_000, ...list);
  const line = list.map((v, i) => `${i * 10},${62 - (v / top) * 58}`).join(" ");
  return el("div", `hub-tile hub-net ${cls}`, el("b", "", name), el("strong", "", speedText(list[29])), el("small", "", `Peak ${speedText(Math.max(...list))}`), art("hub-graph", `<svg viewBox="0 0 290 64" preserveAspectRatio="none"><polygon points="0,64 ${line} 290,64"/><polyline points="${line}"/></svg>`));
}

// A list of apps with a bar behind each name.
function appTile(cls: string, name: string, list: TopApps["cpu"] | undefined): HTMLElement {
  const rows = (list ?? []).slice(0, 5).map((app) => {
    const row = el("div", "hub-app", el("span", "", app.name), el("b", "", `${Math.round(app.percent)}%`));
    row.style.setProperty("--part", `${Math.max(3, app.percent)}%`);
    return row;
  });
  if (!rows.length) rows.push(el("small", "", list ? "Nothing busy right now" : "Measuring\u2026"));
  return el("div", `hub-tile hub-apps ${cls}`, el("b", "", name), ...rows);
}

// The tiles of the page on show.
function tiles(): HTMLElement[] {
  if (page === "plain") return plain;
  if (page === "today") return [weatherTile(), prayerTile()];
  if (page === "network") return [graph("hub-down", "Download", down), graph("hub-up", "Upload", up)];
  if (page === "apps") return [appTile("hub-cpu", "Processor", data.apps?.cpu), appTile("hub-gpu", "Graphics", data.apps?.gpu)];
  const n = data.system;
  if (!n) return [el("div", "hub-tile", el("small", "", "Measuring\u2026"))];
  const ram = n.ramTotal ? Math.round((n.ramUsed / n.ramTotal) * 100) : 0;
  const drives = n.drives.slice(0, n.battery ? 2 : 3).map((d) => {
    const bar = el("i", "hub-bar");
    bar.style.setProperty("--part", `${(d.used / Math.max(1, d.total)) * 100}%`);
    return el("div", "", el("div", "hub-line", el("b", "", d.name), el("small", "", `${(d.total - d.used).toFixed(0)} GB free`)), bar);
  });
  const b = n.battery;
  if (b) {
    const left = b.plugged ? "Plugged in" : b.minutes ? `${Math.floor(b.minutes / 60)} h ${b.minutes % 60} min left` : "On battery";
    drives.push(el("div", `hub-line hub-battery${b.percent <= 20 && !b.plugged ? " low" : ""}`, el("strong", "", `${b.percent}%`), el("small", "", left)));
  }
  return [gauge("CPU", n.cpu, `On for ${Math.floor(n.uptimeMin / 60)} h ${n.uptimeMin % 60} min`), gauge("RAM", ram, `${n.ramUsed.toFixed(1)} of ${n.ramTotal.toFixed(0)} GB`), el("div", "hub-tile hub-store", ...drives)];
}

// The countdown to the next prayer.
function tick(): void {
  const count = box.querySelector(".hub-count");
  if (!count || !data.prayer) return;
  const s = Math.max(0, Math.round((data.prayer.next.at - Date.now()) / 1000));
  count.textContent = `${Math.floor(s / 3600)}:${String(Math.floor(s / 60) % 60).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
}

// Draw the whole card.
function draw(): void {
  box.dataset.page = page;
  const parts = [header(), el("div", "hub-body", ...tiles())];
  if (page !== "plain") {
    const here = PAGES.indexOf(page);
    const go = (step: number) => () => open(PAGES[(here + step + PAGES.length) % PAGES.length]);
    parts.push(el("div", "hub-pager", button("hub-arrow", "Previous page", "\u2039", go(-1)), ...PAGES.map((p, i) => button(i === here ? "hub-dot here" : "hub-dot", TITLES[p], "", () => open(p))), button("hub-arrow", "Next page", "\u203a", go(1))));
  }
  box.replaceChildren(...parts);
  tick();
}

// Only the tiles again (the header and pager stay).
const paint = (): void => { box.querySelector(".hub-body")?.replaceChildren(...tiles()); tick(); };

// New facts arrived: keep them, and redraw if the card is up.
export function put<K extends keyof typeof data>(key: K, value: (typeof data)[K]): void {
  data[key] = value;
  if (key === "weather" || key === "prayer") born[key as "weather" | "prayer"] = Date.now();
  if (box.classList.contains("on")) paint();
}

// Ask for what the page on show needs.
let busy = false;
async function refresh(): Promise<void> {
  if (busy) return;
  busy = true;
  try {
    if (page === "system") put("system", await invoke<Numbers>("pc_numbers"));
    if (page === "apps") put("apps", await invoke<TopApps>("top_apps", { count: Number(getSetting("topAppsCount")) }));
    if (page === "network") {
      const [received, sent] = await invoke<[number, number]>("net_bytes");
      const time = performance.now();
      if (counters) {
        const seconds = (time - counters[2]) / 1000;
        down.push(Math.max(0, received - counters[0]) / seconds);
        up.push(Math.max(0, sent - counters[1]) / seconds);
        down.shift();
        up.shift();
        paint();
      }
      counters = [received, sent, time];
    }
  } catch {
    // A missed reading is not worth a message: the next one comes soon.
  } finally {
    busy = false;
  }
}

// Show a page: draw it, fetch what is missing, keep it alive.
function open(next: Page, seconds?: number): void {
  stop();
  if (next !== "plain") title = TITLES[next];
  page = next;
  height = next === "plain" ? height : 262;
  if (next === "network") counters = null;
  draw();
  showActivity("voice-view", hovered ? null : (seconds ?? stay() / 1000) * 1000);
  if (next === "today") {
    if (Date.now() - born.weather > 600_000) void loaders.weather?.();
    if (Date.now() - born.prayer > 600_000 || data.prayer!.next.at < Date.now()) void loaders.prayer?.();
  } else if (next !== "plain") void refresh();
  // Once a second: the countdown, or new numbers (apps every third second, they cost more).
  let beat = 0;
  timer = window.setInterval(() => {
    beat++;
    if (!box.classList.contains("on")) return;
    if (page === "today") tick();
    else if (page === "system" || page === "network" || (page === "apps" && beat % 3 === 0)) void refresh();
  }, 1000);
}

// What the tools call.
export function showPc(first: Numbers): void { data.system = first; open("system"); }
export function showDisk(drives: Numbers["drives"]): void { if (data.system) data.system.drives = drives; open("system"); }
export function showBattery(battery: NonNullable<Numbers["battery"]>): void { if (data.system) data.system.battery = battery; open("system"); }
export function showWeather(weather: Weather): void { data.weather = weather; born.weather = Date.now(); open("today"); }
export function showPrayer(city: string, times: Prayer["times"], next: Prayer["next"]): void { data.prayer = { city, times, next }; born.prayer = Date.now(); open("today"); }
export function showNetwork(nowDown: number, nowUp: number): void { down.push(nowDown); up.push(nowUp); down.shift(); up.shift(); open("network"); }
export function showTopApps(first: TopApps, _again?: () => Promise<TopApps>): void { data.apps = first; open("apps"); }

// A LIST (to-dos, events): up to six rows.
export function showList(head: string, rows: { text: string; note?: string }[], empty: string): void {
  plain = rows.slice(0, 6).map((row) => el("div", "hub-item", el("i", ""), el("span", "", row.text), el("small", "", row.note ?? "")));
  if (!rows.length) plain = [el("small", "", empty)];
  if (rows.length > 6) plain.push(el("small", "", `and ${rows.length - 6} more`));
  title = head;
  height = 70 + Math.max(1, plain.length) * 34;
  open("plain");
}

// A SUM: the question small, the answer big.
export function showSum(sum: string, answer: string): void {
  plain = [el("div", "hub-tile hub-sum", el("small", "", sum), el("strong", "", answer))];
  title = "Answer";
  height = 150;
  open("plain");
}

// Bytes per second as words.
export function speedText(bytes: number): string {
  return bytes < 1_000_000 ? `${Math.round(bytes / 1000)} KB/s` : `${(bytes / 1_000_000).toFixed(1)} MB/s`;
}
