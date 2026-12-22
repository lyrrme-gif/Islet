// views.ts (engine tools): VOICE VIEWS. Each kind of answer has its OWN card on the island, with no header: black, big numbers and soft glowing lines.

// The island manager, the settings, and calling Rust.
import { registerActivity, showActivity, endActivity } from "../activities";
import { getSetting } from "../settingsStore";
// Where a card leads: the Home widgets and the tabs.
import { isPinned, pinWidget } from "../home/home";
import { openIsland } from "../notch";
import { setTab } from "../tabs/tabs";
import { invoke } from "@tauri-apps/api/core";

// What the tools hand over.
export type Numbers = { cpu: number; ramUsed: number; ramTotal: number; uptimeMin: number; drives: { name: string; used: number; total: number }[]; battery: { percent: number; plugged: boolean; minutes: number | null } | null };
export type ViewHour = { label: string; icon: string; temp: string };
export type TopApps = { cpu: { name: string; percent: number }[]; gpu: { name: string; percent: number }[] };
type Weather = { city: string; temp: string; condition: string; icon: string; range: string; hours: ViewHour[] };
// The speed test so far (null = not measured yet).
type Speed = { ping: number | null; down: number | null; up: number | null; failed: string };
type Prayer = { city: string; times: { name: string; text: string }[]; next: { name: string; text: string; at: number } };

// The kinds of card, and the width and height of each one.
type Page = "weather" | "prayer" | "system" | "network" | "apps" | "speed" | "plain";
const WIDTHS: Record<Page, number> = { weather: 440, prayer: 520, system: 500, network: 500, apps: 500, speed: 460, plain: 400 };
const HEIGHTS: Record<Page, number> = { weather: 190, prayer: 178, system: 206, network: 160, apps: 182, speed: 140, plain: 150 };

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

// The pin: a small drawing of a pushpin.
const PIN = `<svg viewBox="0 0 20 20" fill="currentColor" aria-hidden="true"><path d="M7 2.5h6l-.6 1.6v4l2.4 2.6v1.3h-4.1v4.5l-.7 1.2-.7-1.2V12H5.2v-1.3l2.4-2.6v-4z"/></svg>`;

// The card and what it shows now.
const box = document.createElement("div");
box.id = "voice-view";
box.setAttribute("data-keep-open", "");
// A click on the card (not on a button) opens the place where this subject lives.
box.addEventListener("click", (event) => {
  event.stopPropagation();
  openPlace();
});
let page: Page = "weather";
// The Home widget that shows the same thing as this card ("" = none).
let widgetId = "";
// The words above a list, the speed test numbers, and how to stop a running test.
let title = "";
let speed: Speed = { ping: null, down: null, up: null, failed: "" };
let stopSpeed: (() => void) | null = null;
let plain: HTMLElement[] = [];
let height = 244;
let timer = 0;
let hovered = false;
const stop = (): void => window.clearInterval(timer);
registerActivity({ id: "voice-view", priority: 11, waits: true, answer: true, ms: 12000, element: box, size: () => ({ width: WIDTHS[page], height }), onEnd: () => { stop(); hovered = false; stopSpeed?.(); stopSpeed = null; } });

// Are the views switched on?
export const viewsOn = (): boolean => getSetting("voiceViews") !== "off";

// How long the card stays once the cursor is not on it.
const stay = (): number => Number(getSetting(page === "network" ? "netViewSeconds" : "voiceViewSeconds")) * 1000;
// It does not leave while the cursor rests on it.
box.addEventListener("mouseenter", () => { hovered = true; showActivity("voice-view", null); });
box.addEventListener("mouseleave", () => { if (hovered) { hovered = false; showActivity("voice-view", stay()); } });

// The close cross in the corner. It only shows while the cursor is on the card.
const closer = (): HTMLElement => button("hub-close", "Close", "\u00d7", () => { hovered = false; endActivity("voice-view"); });
// The small grey line that says what a number is, with the subject in colour.
const caption = (words: string, subject = ""): HTMLElement => el("div", "hub-cap", words, el("b", "", subject));

// A glowing ring filled to "percent", its number inside and its name under it.
function gauge(name: string, percent: number, note: string): HTMLElement {
  // Two circles: the dim track, and the lit part on top of it.
  const ring = art("hub-ring", `<svg viewBox="0 0 80 80"><circle cx="40" cy="40" r="34"/><circle class="on" cx="40" cy="40" r="34" pathLength="100" stroke-dasharray="${Math.min(100, percent)} 100"/></svg>`);
  // The number sits on top of the ring.
  return el("div", `hub-gauge hub-${name.toLowerCase()}`, el("div", "hub-dial", ring, el("strong", "", `${percent}%`)), caption(name + " ", note));
}

// WEATHER: the temperature big and glowing, under it the next hours as one glowing line.
function weatherCard(): HTMLElement[] {
  // Nothing yet: say so.
  const w = data.weather;
  if (!w) return [caption("Getting the weather\u2026")];
  // The first five hours, and their temperatures as numbers for the line.
  const hours = w.hours.slice(0, 5);
  const temps = hours.map((h) => parseFloat(h.temp) || 0);
  // The lowest and highest, so the line uses the whole height.
  const low = Math.min(...temps);
  const span = Math.max(1, Math.max(...temps) - low);
  // One point in the middle of each fifth of the width.
  const line = temps.map((t, i) => `${i * 100 + 50},${28 - ((t - low) / span) * 22}`).join(" ");
  // The big line: the drawing, the temperature, then the words.
  const top = el("div", "hub-weather", art("hub-icon big", w.icon), el("strong", "hub-hero", w.temp), el("div", "", caption(w.condition + " in ", w.city), caption(w.range)));
  // The glowing line, and the hours under it.
  const curve = art("hub-curve", `<svg viewBox="0 0 500 34" preserveAspectRatio="none"><polyline pathLength="100" points="${line}"/></svg>`);
  const row = el("div", "hub-hours", ...hours.map((h) => el("div", "", el("b", "", h.temp), el("small", "", h.label))));
  return [top, curve, row];
}

// The sky's colour at each prayer: dawn, noon, afternoon, sunset, night.
export const SKIES = ["#8b8cff", "#ffd15c", "#ffa45c", "#ff6f91", "#5cb2ff"];
// Two waves side by side, so that sliding one wave's width loops without a seam.
export const WAVE = `<svg viewBox="0 0 200 10" preserveAspectRatio="none"><path d="M0 5Q25 0 50 5T100 5T150 5T200 5V10H0Z"/></svg>`;
// PRAYER: the countdown big in the middle, under it a straight line of the day with a light travelling to the next prayer.
function prayerCard(): HTMLElement[] {
  // Nothing yet: say so.
  const p = data.prayer;
  if (!p) return [caption("Getting the prayer times\u2026")];
  // Which of the five comes next.
  const at = p.times.findIndex((t) => t.name === p.next.name);
  // How long is left, then what for and where.
  const top = el("div", "pray-top", el("strong", "hub-count"), caption(`until ${p.next.name} in `, p.city));
  // The line, its lit part and the travelling light.
  const track = el("div", "pray-line", el("i", "pray-lit"), el("i", "pray-orb"));
  // One name and time under each fifth of the line.
  const row = el("div", "pray-row", ...p.times.map((t, i) => el("div", i === at ? "next" : i < at ? "past" : "", el("i", ""), el("b", "", t.name), el("span", "", t.text))));
  // The whole card takes the next prayer's sky colour.
  box.style.setProperty("--sky", SKIES[at]);
  return [top, track, row];
}

// One side of the network card: the speed now, the peak, and a glowing line of the last seconds.
function graph(cls: string, name: string, list: number[]): HTMLElement {
  // The highest value sets the height (never less than 10 KB/s, so quiet lines stay flat).
  const top = Math.max(10_000, ...list);
  // Thirty points across.
  const line = list.map((v, i) => `${i * 10},${46 - (v / top) * 42}`).join(" ");
  // Words first, the drawing under them.
  return el("div", `hub-net ${cls}`, caption(name + " ", "peak " + speedText(Math.max(...list))), el("strong", "", speedText(list[29])), art("hub-graph", `<svg viewBox="0 0 290 50" preserveAspectRatio="none"><polygon points="0,50 ${line} 290,50"/><polyline points="${line}"/></svg>`));
}

// The busiest apps of one chip: a name, its share, and a glowing bar.
function appList(cls: string, name: string, list: TopApps["cpu"] | undefined): HTMLElement {
  // Up to four apps.
  const rows = (list ?? []).slice(0, 4).map((app) => {
    const row = el("div", "hub-app", el("span", "", app.name), el("b", "", `${Math.round(app.percent)}%`));
    // How long its bar is.
    row.style.setProperty("--part", `${Math.max(3, app.percent)}%`);
    return row;
  });
  // No rows: say why.
  if (!rows.length) rows.push(caption(list ? "Nothing busy right now" : "Measuring\u2026"));
  return el("div", `hub-apps ${cls}`, caption(name), ...rows);
}

// SYSTEM: three glowing rings (processor, memory, battery), the drives as thin lines under them.
function systemCard(): HTMLElement[] {
  // Nothing yet: say so.
  const n = data.system;
  if (!n) return [caption("Measuring\u2026")];
  // Memory in use, as a percentage.
  const ram = n.ramTotal ? Math.round((n.ramUsed / n.ramTotal) * 100) : 0;
  const rings = [gauge("CPU", n.cpu, `on ${Math.floor(n.uptimeMin / 60)} h ${n.uptimeMin % 60} min`), gauge("RAM", ram, `${n.ramUsed.toFixed(1)} of ${n.ramTotal.toFixed(0)} GB`)];
  // A PC with a battery gets a third ring.
  const b = n.battery;
  if (b) {
    const left = b.plugged ? "plugged in" : b.minutes ? `${Math.floor(b.minutes / 60)} h ${b.minutes % 60} min left` : "";
    const ring = gauge("Battery", b.percent, left);
    // Low and not charging: it turns red.
    if (b.percent <= 20 && !b.plugged) ring.classList.add("low");
    rings.push(ring);
  }
  // Up to three drives, side by side.
  const drives = n.drives.slice(0, 3).map((d) => {
    const bar = el("i", "hub-bar");
    bar.style.setProperty("--part", `${(d.used / Math.max(1, d.total)) * 100}%`);
    return el("div", "", caption(d.name + " ", `${(d.total - d.used).toFixed(0)} GB free`), bar);
  });
  return [el("div", "hub-rings", ...rings), el("div", "hub-drives", ...drives)];
}

// SPEED TEST: three big numbers, and a bar that fills as each one arrives.
function speedCard(): HTMLElement[] {
  // One number with its name; dots until it is measured.
  const value = (name: string, unit: string, v: number | null, digits: number): HTMLElement => el("div", "", el("strong", "", v === null ? "\u2026" : v.toFixed(digits)), caption(name + " ", unit));
  const numbers = el("div", "hub-speed", value("Ping", "ms", speed.ping, 0), value("Download", "Mbps", speed.down, 1), value("Upload", "Mbps", speed.up, 1));
  // A third of the bar for each finished part.
  const done = [speed.ping, speed.down, speed.up].filter((v) => v !== null).length;
  const bar = el("i", stopSpeed ? "hub-progress running" : "hub-progress");
  bar.style.setProperty("--part", `${Math.max(6, (done / 3) * 100)}%`);
  // What went wrong, if something did.
  return speed.failed ? [numbers, caption("Test failed: ", speed.failed)] : [numbers, bar];
}

// What the page on show is made of.
function tiles(): HTMLElement[] {
  if (page === "plain") return plain;
  if (page === "weather") return weatherCard();
  if (page === "prayer") return prayerCard();
  if (page === "system") return systemCard();
  if (page === "speed") return speedCard();
  if (page === "network") return [graph("hub-down", "Download", down), graph("hub-up", "Upload", up)];
  return [appList("hub-cpu", "Processor", data.apps?.cpu), appList("hub-gpu", "Graphics", data.apps?.gpu)];
}

// The countdown to the next prayer, and how much of the wait since the one before has passed.
function tick(): void {
  const count = box.querySelector(".hub-count");
  const p = data.prayer;
  if (!count || !p) return;
  const s = Math.max(0, Math.round((p.next.at - Date.now()) / 1000));
  // Under an hour the "0 h" is left out.
  const hours = Math.floor(s / 3600);
  count.textContent = `${hours ? `${hours} h ` : ""}${Math.floor(s / 60) % 60} min`;
  // Minutes between the previous prayer and the next one (over midnight too).
  const minutes = (text: string): number => Number(text.slice(0, 2)) * 60 + Number(text.slice(3, 5));
  const at = p.times.findIndex((t) => t.name === p.next.name);
  const whole = ((minutes(p.next.text) - minutes(p.times[(at + 4) % 5].text) + 1440) % 1440) * 60;
  // The part of the wait that has passed, from 0 to 1.
  const part = Math.max(0, Math.min(1, 1 - s / whole));
  // The light goes from the dot before to the next dot (from the left edge when the next one is the first).
  const from = at === 0 ? 0 : (at - 0.5) * 20;
  box.style.setProperty("--now", `${from + ((at + 0.5) * 20 - from) * part}%`);
}

// The Home widget of the page on show.
const WIDGET_OF: Partial<Record<Page, string>> = { weather: "weather", prayer: "prayer", system: "pc", network: "network", apps: "apps", speed: "speed" };

// Open the tab or the Home widget behind this card. Nothing happens when there is no such place.
function openPlace(): void {
  // The to-do list has its own tab; everything else must be on Home.
  const tab = widgetId === "todo" ? "todo" : widgetId && isPinned(widgetId) ? "home" : "";
  if (!tab) return;
  // The card is done, the island opens there.
  hovered = false;
  endActivity("voice-view");
  openIsland();
  setTab(tab);
}

// The pin button: it puts the same subject on Home as a widget. Lit = it is there already.
function pin(): HTMLElement {
  const made = button(isPinned(widgetId) ? "hub-pin done" : "hub-pin", "Pin to Home", "", () => {
    const ok = pinWidget(widgetId);
    made.classList.add(ok ? "done" : "full");
    made.title = ok ? "On Home" : "No room left on Home";
  });
  made.innerHTML = PIN;
  made.title = isPinned(widgetId) ? "On Home" : "Pin to Home";
  return made;
}

// Draw the whole card.
function draw(): void {
  box.dataset.page = page;
  const parts = [el("div", "hub-body", ...tiles()), closer(), ...(widgetId ? [pin()] : [])];
  box.replaceChildren(...parts);
  tick();
}

// Only the content again (the close cross stays).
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
function open(next: Page, seconds?: number, place = ""): void {
  stop();
  page = next;
  widgetId = WIDGET_OF[next] ?? place;
  if (next !== "plain") height = HEIGHTS[next];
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
// The speed test: called again after every finished part. "cancel" is given while it still runs, and then the card stays.
export function showSpeed(now: Speed, cancel: (() => void) | null): void {
  speed = now;
  // A new part of a test that is already on the card only repaints it.
  const shown = page === "speed" && box.classList.contains("on");
  stopSpeed = cancel;
  if (shown) { paint(); showActivity("voice-view", cancel || hovered ? null : stay()); return; }
  open("speed");
  if (cancel) showActivity("voice-view", null);
}
// The speed test was cancelled by voice: take its card away.
export function closeSpeed(): void { if (page === "speed") endActivity("voice-view"); }
export function showNetwork(nowDown: number, nowUp: number): void { down.push(nowDown); up.push(nowUp); down.shift(); up.shift(); open("network"); }
export function showTopApps(first: TopApps, _again?: () => Promise<TopApps>): void { data.apps = first; open("apps"); }

// A LIST (to-dos, events): a small caption, then up to six rows with a glowing dot each.
export function showList(head: string, rows: { text: string; note?: string }[], empty: string, place = ""): void {
  title = head;
  plain = rows.slice(0, 6).map((row) => el("div", "hub-item", el("i", ""), el("span", "", row.text), el("small", "", row.note ?? "")));
  // Nothing to list, or more than fits.
  if (!rows.length) plain = [caption(empty)];
  if (rows.length > 6) plain.push(caption(`and ${rows.length - 6} more`));
  height = 52 + plain.length * 30;
  plain.unshift(caption(title + " ", rows.length ? String(rows.length) : ""));
  open("plain", undefined, place);
}

// A SUM: the question small, the answer big and glowing.
export function showSum(sum: string, answer: string): void {
  plain = [el("div", "hub-sum", caption(sum), el("strong", "hub-hero", answer))];
  height = 120;
  open("plain");
}

// Bytes per second as words.
export function speedText(bytes: number): string {
  return bytes < 1_000_000 ? `${Math.round(bytes / 1000)} KB/s` : `${(bytes / 1_000_000).toFixed(1)} MB/s`;
}
