// views.ts (engine tools): VOICE VIEWS. Each kind of answer has its OWN card on the island, with the same header (day ring, date, time).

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

// The kinds of card, their headings and widths.
type Page = "weather" | "prayer" | "system" | "network" | "apps" | "plain";
const TITLES: Record<Page, string> = { weather: "Weather", prayer: "Prayer", system: "System", network: "Network", apps: "Apps", plain: "" };
const WIDTHS: Record<Page, number> = { weather: 420, prayer: 540, system: 560, network: 520, apps: 560, plain: 440 };

// The newest facts of each kind.
const data: { weather?: Weather; prayer?: Prayer; system?: Numbers; apps?: TopApps } = {};
// The last 30 network speeds (bytes per second).
const down: number[] = new Array(30).fill(0);
const up: number[] = new Array(30).fill(0);
let counters: [number, number, number] | null = null;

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
let page: Page = "weather";
let title = "";
let plain: HTMLElement[] = [];
let height = 244;
let timer = 0;
let hovered = false;
const stop = (): void => window.clearInterval(timer);
registerActivity({ id: "voice-view", priority: 11, waits: true, ms: 12000, element: box, size: () => ({ width: WIDTHS[page], height }), onEnd: () => { stop(); hovered = false; } });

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

// The five places on the sun's path: Fajr at the horizon, Dhuhr at the top, Maghrib setting, Isha below.
const SPOTS = [[30, 92], [95, 34], [160, 50], [225, 88], [290, 108]];
// PRAYER: the next one on the left, the sun's path on the right with a light that sends out rings at the next prayer.
function prayerCard(): HTMLElement[] {
  const p = data.prayer;
  if (!p) return [el("small", "", "Getting the prayer times\u2026")];
  const at = p.times.findIndex((t) => t.name === p.next.name);
  const [x, y] = SPOTS[at];
  const words = el("div", "pray-words", el("small", "", "Next in ", el("span", "", p.city)), el("strong", "", p.next.name), el("div", "pray-when", el("b", "", p.next.text), el("span", "hub-count")), el("i", "pray-bar"));
  const points = SPOTS.map(([px, py], i) => `<circle class="pray-dot" cx="${px}" cy="${py}" r="3.5"/><text class="${i === at ? "on" : ""}" x="${px}" y="134">${p.times[i].name}</text><text class="time ${i === at ? "on" : ""}" x="${px}" y="149">${p.times[i].text}</text>`).join("");
  const rings = [0, 1, 2].map((i) => `<circle class="pray-ring" cx="${x}" cy="${y}" r="9" style="animation-delay:${i}s"/>`).join("");
  const sky = art("pray-sky", `<svg viewBox="0 0 320 156"><defs><radialGradient id="pray-glow"><stop offset="0" stop-color="#ffe9a8"/><stop offset="0.35" stop-color="#ffc65c" stop-opacity="0.55"/><stop offset="1" stop-color="#ffb43c" stop-opacity="0"/></radialGradient></defs><path class="pray-horizon" d="M8 92H312"/><path class="pray-path" d="M30 92C48 62 68 34 95 34S140 42 160 50S205 74 225 88S265 106 290 108"/>${points}${rings}<circle class="pray-glow" cx="${x}" cy="${y}" r="24" fill="url(#pray-glow)"/><circle class="pray-sun" cx="${x}" cy="${y}" r="6.5"/></svg>`);
  return [words, sky];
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
  if (page === "weather") return [weatherTile()];
  if (page === "prayer") return prayerCard();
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

// The countdown to the next prayer, and how much of the wait since the one before has passed.
function tick(): void {
  const count = box.querySelector(".hub-count");
  const p = data.prayer;
  if (!count || !p) return;
  const s = Math.max(0, Math.round((p.next.at - Date.now()) / 1000));
  count.textContent = `in ${Math.floor(s / 3600)} h ${Math.floor(s / 60) % 60} min`;
  // Minutes between the previous prayer and the next one (over midnight too).
  const minutes = (text: string): number => Number(text.slice(0, 2)) * 60 + Number(text.slice(3, 5));
  const at = p.times.findIndex((t) => t.name === p.next.name);
  const whole = ((minutes(p.next.text) - minutes(p.times[(at + 4) % 5].text) + 1440) % 1440) * 60;
  box.querySelector<HTMLElement>(".pray-bar")?.style.setProperty("--part", `${Math.max(2, Math.min(100, 100 - (s / whole) * 100))}%`);
}

// Draw the whole card.
function draw(): void {
  box.dataset.page = page;
  const parts = [header(), el("div", "hub-body", ...tiles())];
  box.replaceChildren(...parts);
  tick();
}

// Only the tiles again (the header and pager stay).
const paint = (): void => { box.querySelector(".hub-body")?.replaceChildren(...tiles()); tick(); };

// New facts arrived: keep them, and repaint only the tiles.
function put<K extends keyof typeof data>(key: K, value: (typeof data)[K]): void {
  data[key] = value;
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
  height = next === "plain" ? height : 244;
  if (next === "network") counters = null;
  draw();
  showActivity("voice-view", hovered ? null : (seconds ?? stay() / 1000) * 1000);
  void refresh();
  // Once a second: the countdown, or new numbers (apps every third second, they cost more).
  let beat = 0;
  timer = window.setInterval(() => {
    beat++;
    if (!box.classList.contains("on")) return;
    if (page === "prayer") tick();
    else if (page === "system" || page === "network" || (page === "apps" && beat % 3 === 0)) void refresh();
  }, 1000);
}

// What the tools call.
export function showPc(first: Numbers): void { data.system = first; open("system"); }
export function showDisk(drives: Numbers["drives"]): void { if (data.system) data.system.drives = drives; open("system"); }
export function showBattery(battery: NonNullable<Numbers["battery"]>): void { if (data.system) data.system.battery = battery; open("system"); }
export function showWeather(weather: Weather): void { data.weather = weather; open("weather"); }
export function showPrayer(city: string, times: Prayer["times"], next: Prayer["next"]): void { data.prayer = { city, times, next }; open("prayer"); }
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
