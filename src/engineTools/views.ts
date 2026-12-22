// views.ts (engine tools): VOICE VIEWS. When a question has an answer worth seeing (PC, disk, battery, weather, lists, a sum), it is drawn on one card on the island, not only said.

// The island manager.
import { registerActivity, showActivity, endActivity } from "../activities";
// The settings.
import { getSetting } from "../settingsStore";
// Calling Rust.
import { invoke } from "@tauri-apps/api/core";

// The numbers Rust measures (pcstats.rs, pc_numbers).
export type Numbers = {
  cpu: number; ramUsed: number; ramTotal: number; uptimeMin: number;
  drives: { name: string; used: number; total: number }[];
  battery: { percent: number; plugged: boolean; minutes: number | null } | null;
};

// One hour of the weather strip.
export type ViewHour = { label: string; icon: string; temp: string };

// The one card. A click on it closes it.
const box = document.createElement("div");
box.id = "voice-view";
box.setAttribute("data-keep-open", "");
let height = 150;
// The timer that keeps the PC numbers moving.
let live = 0;
const stopLive = (): void => window.clearInterval(live);
registerActivity({ id: "voice-view", priority: 11, waits: true, ms: 12000, element: box, size: () => ({ width: 360, height }), onEnd: stopLive });
box.addEventListener("click", (event) => {
  event.stopPropagation();
  stopLive();
  endActivity("voice-view");
});

// Are the views switched on?
export const viewsOn = (): boolean => getSetting("voiceViews") !== "off";

// A new element with a class and, maybe, words.
function el(tag: string, cls: string, text = ""): HTMLElement {
  const made = document.createElement(tag);
  made.className = cls;
  made.textContent = text;
  return made;
}

// Put a view on the card and show it for the chosen time.
function show(kind: string, tall: number, parts: HTMLElement[], seconds = Number(getSetting("voiceViewSeconds"))): void {
  stopLive();
  height = tall;
  box.dataset.kind = kind;
  box.replaceChildren(...parts);
  showActivity("voice-view", seconds * 1000);
}

// A ring filled to "percent", with words in the middle.
function ring(percent: number, middle: string): HTMLElement {
  const made = el("div", "vv-ring");
  made.innerHTML = `<svg viewBox="0 0 40 40" aria-hidden="true"><circle class="vv-track" cx="20" cy="20" r="17"/><circle class="vv-level" cx="20" cy="20" r="17" pathLength="100" stroke-dasharray="${Math.max(0, Math.min(100, percent))} 100"/></svg>`;
  made.append(el("span", "", middle));
  return made;
}

// PC: processor and memory rings, each with a line of the last half minute.
export function showPc(first: Numbers): void {
  const past: Record<"cpu" | "ram", number[]> = { cpu: [], ram: [] };
  const columns = (["cpu", "ram"] as const).map((key) => {
    const column = el("div", `vv-col vv-${key}`);
    column.append(el("b", "vv-head", key === "cpu" ? "CPU" : "RAM"), el("div", "vv-row"), el("small", "vv-sub"));
    const line = el("div", "vv-spark");
    line.innerHTML = `<svg viewBox="0 0 100 24" preserveAspectRatio="none" aria-hidden="true"><polyline/></svg>`;
    column.append(line);
    return column;
  });
  // Write new numbers into the two columns.
  const paint = (n: Numbers): void => {
    const values = { cpu: n.cpu, ram: n.ramTotal ? Math.round((n.ramUsed / n.ramTotal) * 100) : 0 };
    (["cpu", "ram"] as const).forEach((key, index) => {
      const column = columns[index];
      const list = past[key];
      // The first time, a flat line at the first value.
      if (!list.length) list.push(...Array(30).fill(values[key]));
      list.push(values[key]);
      list.shift();
      column.querySelector(".vv-row")!.replaceChildren(ring(values[key], ""), el("strong", "", `${values[key]}%`));
      column.querySelector(".vv-sub")!.textContent = key === "cpu" ? `On for ${Math.floor(n.uptimeMin / 60)} h ${n.uptimeMin % 60} min` : `${n.ramUsed.toFixed(1)} / ${n.ramTotal.toFixed(0)} GB`;
      column.querySelector("polyline")!.setAttribute("points", list.map((v, i) => `${(i * 100) / 29},${23 - v * 0.22}`).join(" "));
    });
  };
  paint(first);
  show("pc", 156, [...columns]);
  // Keep it moving while it is on the island.
  let busy = false;
  live = window.setInterval(() => {
    if (busy || !box.classList.contains("on")) return;
    busy = true;
    invoke<Numbers>("pc_numbers").then(paint).catch(() => {}).finally(() => (busy = false));
  }, 1000);
}

// DISK: for each drive the used space, the free space and a bar of dots.
export function showDisk(drives: Numbers["drives"]): void {
  const parts = drives.slice(0, 3).map((drive) => {
    const one = el("div", "vv-drive");
    const top = el("div", "vv-line");
    top.append(el("strong", "", `${drive.name} ${drive.used.toFixed(1)} GB`), el("span", "", `of ${drive.total.toFixed(0)} GB`));
    const bar = el("div", "vv-dots");
    const filled = Math.round((drive.used / Math.max(1, drive.total)) * 200);
    bar.append(...Array.from({ length: 200 }, (_, i) => el("i", i < filled ? "full" : "")));
    one.append(top, el("small", "", `${(drive.total - drive.used).toFixed(1)} GB available`), bar);
    return one;
  });
  show("disk", 22 + parts.length * 82, [...parts]);
}

// BATTERY: a big ring.
export function showBattery(b: NonNullable<Numbers["battery"]>): void {
  const words = el("div", "vv-words");
  const left = b.minutes ? `${Math.floor(b.minutes / 60)} h ${b.minutes % 60} min left` : "On battery";
  words.append(el("strong", "", `${b.percent}%`), el("small", "", b.plugged ? (b.percent >= 100 ? "Fully charged" : "Plugged in") : left));
  show(b.percent <= 20 && !b.plugged ? "battery low" : "battery", 110, [ring(b.percent, "\u26A1"), words]);
}

// WEATHER: the city and temperature, the sky and high / low, and the next hours.
export function showWeather(w: { city: string; temp: string; condition: string; icon: string; range: string; hours: ViewHour[] }): void {
  const top = el("div", "vv-line");
  const left = el("div", "vv-words");
  left.append(el("b", "", w.city), el("strong", "", w.temp));
  const right = el("div", "vv-words vv-right");
  const picture = el("i", "vv-icon");
  picture.innerHTML = w.icon;
  right.append(picture, el("b", "", w.condition), el("small", "", w.range));
  top.append(left, right);
  const hours = el("div", "vv-hours");
  for (const hour of w.hours) {
    const column = el("div", "");
    const small = el("i", "vv-icon");
    small.innerHTML = hour.icon;
    column.append(el("small", "", hour.label), small, el("b", "", hour.temp));
    hours.append(column);
  }
  show("weather", w.hours.length ? 172 : 108, [top, hours]);
}

// A LIST (to-dos, events): a heading and up to six rows.
export function showList(head: string, rows: { text: string; note?: string }[], empty: string): void {
  const list = el("div", "vv-list");
  for (const row of rows.slice(0, 6)) {
    const line = el("div", "vv-item");
    line.append(el("span", "", row.text), el("small", "", row.note ?? ""));
    list.append(line);
  }
  if (!rows.length) list.append(el("small", "", empty));
  if (rows.length > 6) list.append(el("small", "", `and ${rows.length - 6} more`));
  show("list", 50 + Math.max(1, Math.min(7, rows.length)) * 24, [el("b", "vv-head", head), list]);
}

// A SUM: the question small, the answer big.
export function showSum(sum: string, answer: string): void {
  show("sum", 90, [el("small", "", sum), el("strong", "", `= ${answer}`)]);
}

// PRAYER: the next one with a countdown that ticks, and the five times of the day.
export function showPrayer(city: string, times: { name: string; text: string }[], next: { name: string; text: string; at: number }): void {
  const top = el("div", "vv-line");
  const left = el("div", "vv-words");
  left.append(el("b", "vv-head", city), el("strong", "", next.name), el("small", "", next.text));
  const count = el("strong", "vv-count");
  top.append(left, count);
  const row = el("div", "vv-hours");
  for (const prayer of times) {
    const column = el("div", prayer.name === next.name ? "vv-next" : "");
    column.append(el("small", "", prayer.name), el("b", "", prayer.text));
    row.append(column);
  }
  show("prayer", 132, [top, row]);
  // Hours, minutes and seconds left.
  const tick = (): void => {
    const s = Math.max(0, Math.round((next.at - Date.now()) / 1000));
    count.textContent = `${Math.floor(s / 3600)}:${String(Math.floor(s / 60) % 60).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
  };
  tick();
  live = window.setInterval(tick, 1000);
}

// Bytes per second as words: KB/s below one megabyte, else MB/s.
export function speedText(bytes: number): string {
  return bytes < 1_000_000 ? `${Math.round(bytes / 1000)} KB/s` : `${(bytes / 1_000_000).toFixed(1)} MB/s`;
}

// NETWORK: two graphs of the last 30 seconds, one new point a second while the card is up.
export function showNetwork(down: number, up: number): void {
  // One graph: its heading, its number and its line.
  const graph = (cls: string, head: string) => {
    const block = el("div", `vv-net ${cls}`);
    const top = el("div", "vv-line");
    const value = el("strong", "");
    top.append(el("small", "", head), value);
    block.append(top);
    block.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 290 30" preserveAspectRatio="none" aria-hidden="true"><polyline/></svg>`);
    // The 30 points, all zero at first.
    const points: number[] = new Array(30).fill(0);
    // Add one point and draw the line again.
    const add = (bytes: number): void => {
      points.push(bytes);
      points.shift();
      // The tallest point fills the box; under 10 KB/s stays low, so a quiet network looks quiet.
      const top = Math.max(10_000, ...points);
      block.querySelector("polyline")!.setAttribute("points", points.map((p, i) => `${i * 10},${28 - (p / top) * 26}`).join(" "));
      value.textContent = speedText(bytes);
    };
    return { block, add };
  };
  const incoming = graph("vv-down", "Download");
  const outgoing = graph("vv-up", "Upload");
  incoming.add(down);
  outgoing.add(up);
  show("network", 160, [incoming.block, outgoing.block], Number(getSetting("netViewSeconds")));
  // The counters and the time of the last look.
  let last: [number, number] | null = null;
  let when = 0;
  live = window.setInterval(async () => {
    const now = await invoke<[number, number]>("net_bytes").catch(() => null);
    if (!now) return;
    const time = performance.now();
    if (last) {
      const seconds = (time - when) / 1000;
      incoming.add(Math.max(0, now[0] - last[0]) / seconds);
      outgoing.add(Math.max(0, now[1] - last[1]) / seconds);
    }
    last = now;
    when = time;
  }, 1000);
}

// The two lists Rust measures (topapps.rs).
export type TopApps = { cpu: { name: string; percent: number }[]; gpu: { name: string; percent: number }[] };

// TOP APPS: processor on the left, graphics on the right, each app with a bar; asked again every 2.5 seconds.
export function showTopApps(first: TopApps, again: () => Promise<TopApps>): void {
  const row = el("div", "vv-apps");
  // Draw both columns from one reading.
  const draw = (apps: TopApps): void => {
    const column = (head: string, cls: string, list: TopApps["cpu"]): HTMLElement => {
      const made = el("div", `vv-column ${cls}`);
      made.append(el("small", "vv-head", head));
      for (const app of list) {
        const line = el("div", "vv-line");
        line.append(el("span", "", app.name), el("b", "", `${Math.round(app.percent)}%`));
        const bar = el("i", "");
        bar.style.setProperty("--part", `${app.percent}%`);
        made.append(line, bar);
      }
      if (!list.length) made.append(el("small", "", "Nothing noticeable"));
      return made;
    };
    row.replaceChildren(column("CPU", "vv-apps-cpu", apps.cpu), column("GPU", "vv-apps-gpu", apps.gpu));
  };
  draw(first);
  show("apps", 44 + Number(getSetting("topAppsCount")) * 27, [row]);
  live = window.setInterval(async () => {
    const apps = await again().catch(() => null);
    if (apps) draw(apps);
  }, 2500);
}
