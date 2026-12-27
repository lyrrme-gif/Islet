// alerts.ts: the ALERT POP-UPS. The island tells you things on its own: a prayer coming and its time, a calendar event, rain on the way, a PC that is nearly full, a full battery. One box for all of them; each kind has its own colour and its own switch in Settings > Pop-ups.
import { invoke } from "@tauri-apps/api/core";
import { registerActivity, showActivity, heldPill } from "../activities";
import { getSetting } from "../settingsStore";
import { eventsBetween } from "../calendarStore";
import { place, readPrayers } from "../engineTools/prayer";

type Kind = "prayer" | "event" | "rain" | "pc" | "battery";
type Alert = { kind: Kind; title: string; state: string };

// The picture of each kind, on a 24 x 24 grid.
const ICONS: Record<Kind, string> = {
  prayer: "M15.5 5.5a7.5 7.5 0 1 0 3 10.5 6 6 0 0 1-3-10.5z", // a crescent
  event: "M6 6.5h12v11H6zM6 10h12M9 4.5v3M15 4.5v3", // a calendar page
  rain: "M7.5 13a3.5 3.5 0 0 1 .5-7 4.5 4.5 0 0 1 8.5 1.5 2.8 2.8 0 0 1-.5 5.5zM9 16l-1 3M13 16l-1 3M17 16l-1 3", // a cloud with drops
  pc: "M5 6h14v9H5zM9 19h6M12 15v4", // a screen
  battery: "M4 8h14v8H4zM20.5 11v2M7 11v2M10 11v2M13 11v2", // a full battery
};

// The box, built once; the activity manager puts it in the island.
const box = document.createElement("div");
box.id = "alert-popup";
box.innerHTML = `<i><svg viewBox="0 0 24 24" aria-hidden="true"><path/></svg></i><div><small></small><b></b></div><span></span>`;
const icon = box.querySelector("path")!;
const titleEl = box.querySelector("b")!;
const labelEl = box.querySelector("small")!; // the small label over the title
// The label of each kind.
const LABELS: Record<Kind, string> = { prayer: "Prayer", event: "Calendar", rain: "Weather", pc: "System", battery: "Battery" };
const stateEl = box.querySelector("span")!;
const waitingPill = heldPill("Alert");
// priority 32: above a to-do reminder. waits: a stronger pop-up only delays it.
registerActivity({ id: "alert", priority: 32, waits: true, held: () => waitingPill, ms: 8000, element: box, size: () => ({ width: 340, height: 62 }) });

// Several alerts at once show one after the other.
const queue: Alert[] = [];
let showing = false;
function next(): void {
  const a = queue.shift();
  showing = !!a;
  if (!a) return;
  box.dataset.kind = a.kind;
  icon.setAttribute("d", ICONS[a.kind]);
  labelEl.textContent = LABELS[a.kind];
  titleEl.textContent = a.title;
  stateEl.textContent = a.state;
  const ms = Number(getSetting("alertSeconds")) * 1000;
  showActivity("alert", ms);
  window.setTimeout(next, ms + 600);
}
function push(a: Alert): void {
  queue.push(a);
  if (!showing) next();
}

// What was already said, so nothing shows twice (also after a restart).
const SEEN_KEY = "islet.alertsSeen";
function once(key: string, a: Alert): void {
  let seen: Record<string, number> = {};
  try { seen = JSON.parse(localStorage.getItem(SEEN_KEY) ?? "{}"); } catch { /* start empty */ }
  if (seen[key]) return;
  const now = Date.now();
  for (const k in seen) if (now - seen[k] > 2 * 86_400_000) delete seen[k]; // forget old ones
  seen[key] = now;
  try { localStorage.setItem(SEEN_KEY, JSON.stringify(seen)); } catch { /* may show again */ }
  push(a);
}

const on = (id: string) => getSetting(id) !== "off";
// Something that starts at "at": say it some minutes before, and again when it starts (up to 5 minutes late, for a PC that was asleep).
function timed(kind: Kind, key: string, title: string, at: number, lead: number): void {
  const left = at - Date.now();
  if (left > 0 && lead > 0 && left <= lead * 60_000) once(`${key}:before`, { kind, title, state: `in ${Math.ceil(left / 60_000)} min` });
  if (left <= 0 && left > -5 * 60_000) once(`${key}:now`, { kind, title, state: "Now" });
}

// The prayer times are asked once and kept, until the last one has passed, or the day, city or method changes.
let prayers: { name: string; at: number }[] = [];
let prayersFor = "";
let prayerRetry = 0;
async function checkPrayers(): Promise<void> {
  if (!on("alertPrayer")) return;
  const now = Date.now();
  const wanted = `${new Date().toDateString()}|${getSetting("weatherCity")}|${getSetting("prayerMethod")}`;
  const used = !prayers.length || now > prayers[prayers.length - 1].at + 5 * 60_000;
  if ((used || wanted !== prayersFor) && now >= prayerRetry) {
    prayerRetry = now + 10 * 60_000; // no internet: try again in 10 minutes
    prayers = (await readPrayers()).shown;
    prayersFor = wanted;
    prayerRetry = 0;
  }
  // The reminders before the adhan that are switched on (0 = off), the nearest one first.
  const leads = [Number(getSetting("alertPrayerMinutes")), Number(getSetting("alertPrayerSecond"))].filter((m) => m > 0).sort((a, b) => a - b);
  for (const p of prayers) {
    const left = p.at - Date.now(); // time until the adhan
    const key = `prayer:${p.name}:${p.at}`; // names this prayer, so nothing is said twice
    // Only the nearest reminder that is due (a PC that just woke does not show both).
    const lead = leads.find((m) => left > 0 && left <= m * 60_000);
    if (lead) once(`${key}:${lead}`, { kind: "prayer", title: p.name, state: `in ${Math.ceil(left / 60_000)} min` });
    // At the adhan (up to 5 minutes late, for a PC that was asleep).
    if (left <= 0 && left > -5 * 60_000 && on("alertPrayerAdhan")) once(`${key}:now`, { kind: "prayer", title: p.name, state: "Adhan" });
  }
}

function checkEvents(): void {
  if (!on("alertEvent")) return;
  const now = Date.now();
  const lead = Number(getSetting("alertEventMinutes"));
  for (const e of eventsBetween(now - 5 * 60_000, now + lead * 60_000 + 60_000)) {
    if (!e.allDay) timed("event", `event:${e.id}:${e.start}`, e.title, e.start, lead);
  }
}

// Rain: looked up every 30 minutes; said at most once in 6 hours.
let rainNext = 0;
let rainSaid = 0;
async function checkRain(): Promise<void> {
  const now = Date.now();
  if (!on("alertRain") || now < rainNext || now - rainSaid < 6 * 3_600_000) return;
  rainNext = now + 30 * 60_000;
  const { lat, lon } = await place();
  const r = await fetch(`https://api.open-meteo.com/v1/forecast?latitude=${lat}&longitude=${lon}&hourly=precipitation_probability&forecast_hours=3&timeformat=unixtime`, { signal: AbortSignal.timeout(7000) });
  if (!r.ok) return;
  const h = ((await r.json()) as { hourly: { time: number[]; precipitation_probability: number[] } }).hourly;
  const i = h.precipitation_probability.findIndex((p) => p >= 60);
  if (i < 0) return;
  rainSaid = now;
  const minutes = Math.round((h.time[i] * 1000 - now) / 60_000);
  once(`rain:${Math.floor(now / 21_600_000)}`, { kind: "rain", title: "Rain coming", state: minutes > 5 ? `in ${minutes} min` : "Now" });
}

// PC: memory nearly full for 3 minutes in a row, or little room left on C:.
let fullMemory = 0;
async function checkPc(): Promise<void> {
  if (!on("alertPc")) return;
  const text = await invoke<string>("pc_stats");
  const mem = /Memory: ([\d.]+) of ([\d.]+)/.exec(text);
  const percent = mem ? Math.round((100 * +mem[1]) / +mem[2]) : 0;
  fullMemory = percent >= 92 ? fullMemory + 1 : 0;
  if (fullMemory >= 3) once(`ram:${Math.floor(Date.now() / 3_600_000)}`, { kind: "pc", title: "Memory almost full", state: `${percent}%` });
  const disk = /Disk C: (\d+) GB free/.exec(text);
  if (disk && +disk[1] < 10) once(`disk:${new Date().toDateString()}`, { kind: "pc", title: "Disk C: almost full", state: `${disk[1]} GB left` });
}

// A full battery: said once each time the charger is plugged in.
type Battery = { level: number; charging: boolean; addEventListener: (type: string, run: () => void) => void };
function watchBattery(): void {
  const get = (navigator as unknown as { getBattery?: () => Promise<Battery> }).getBattery;
  if (!get) return;
  void get.call(navigator).then((b) => {
    let said = b.charging && b.level >= 1; // already full at start: not news
    const look = () => {
      if (!b.charging) said = false;
      else if (b.level >= 1 && !said) {
        said = true;
        if (on("alertBattery")) push({ kind: "battery", title: "Battery full", state: "Unplug" });
      }
    };
    b.addEventListener("levelchange", look);
    b.addEventListener("chargingchange", look);
  }).catch(() => {});
}

// Start watching. main.ts calls this once. A check that fails (no internet) is simply tried again later.
export function initAlerts(): void {
  const often = () => {
    void checkPrayers().catch(() => {});
    checkEvents();
    void checkRain().catch(() => {});
  };
  often();
  window.setInterval(often, 20_000);
  window.setInterval(() => void checkPc().catch(() => {}), 60_000);
  watchBattery();
}

// Console test: notch.alert("prayer").
export function testAlert(kind: Kind = "prayer"): void {
  const sample: Record<Kind, [string, string]> = { prayer: ["Maghrib", "in 15 min"], event: ["Team meeting", "Now"], rain: ["Rain coming", "in 40 min"], pc: ["Memory almost full", "94%"], battery: ["Battery full", "Unplug"] };
  push({ kind, title: sample[kind][0], state: sample[kind][1] });
}
