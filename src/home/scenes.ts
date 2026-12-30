// scenes.ts: Battery, Disk, Today, Prayer and Network in the same picture style as the Weather widget: a heavy name top left, the number top right, and a sun over a see-through hill. The sun climbs with the number.
import { invoke } from "@tauri-apps/api/core"; // call Rust commands
import { el, widget } from "./islandwidgets"; // the shared widget frame
import { readPrayers } from "../engineTools/prayer"; // the prayer times
import { speedText } from "../engineTools/views"; // "2.4 MB/s"
import { getSetting } from "../settingsStore"; // the city and the prayer method

// Make one scene widget. "read" gives the words and how high the sun stands (0 to 1).
type Look = { name: string; value: string; note: string; level: number };
function scene(id: string, label: string, color: string, every: number, read: () => Look | Promise<Look>) {
  let box: HTMLElement;
  const paint = async (): Promise<void> => {
    const look = await read();
    box.querySelector(".sc-name")!.textContent = look.name; // textContent: names can come from outside
    box.querySelector(".sc-value")!.textContent = look.value;
    box.querySelector(".sc-note")!.textContent = look.note;
    box.style.setProperty("--level", String(Math.max(0, Math.min(1, look.level))));
  };
  return widget(id, label, () => {
    box = el("div", "scene", `<i class="sc-sun"></i><i class="sc-hill"></i><b class="sc-name"></b><b class="sc-value"></b><span class="sc-note"></span>`);
    box.style.setProperty("--sun", color);
    return box;
  }, every, () => void paint().catch(() => {})); // no answer: keep what is shown
}

// Battery: this PC, and the first Bluetooth thing that reports its own.
export const batteryWidget = scene("battery", "Battery", "#30d158", 10_000, async () => {
  const pc = await (navigator as unknown as { getBattery?: () => Promise<{ level: number; charging: boolean }> }).getBattery?.();
  const devices = await invoke<{ name: string; percent: number }[]>("bluetooth_batteries").catch(() => []);
  const other = devices[0] ? `${devices[0].name} ${devices[0].percent}%` : "";
  if (!pc) return { name: "Battery", value: "--", note: other, level: 0 };
  return { name: pc.charging ? "Charging" : "Battery", value: `${Math.round(pc.level * 100)}%`, note: other, level: pc.level };
});

// Disk: the free room on C:.
export const diskWidget = scene("disk", "Disk", "#bf5af2", 60_000, async () => {
  const free = Number(/Disk C: (\d+) GB free/.exec(await invoke<string>("pc_stats"))?.[1] ?? NaN);
  return { name: "Disk C:", value: Number.isNaN(free) ? "--" : `${free} GB`, note: "free", level: free / 500 };
});

// Today: how far the day and the year are.
export const todayWidget = scene("today", "Today", "#ff9f0a", 30_000, () => {
  const now = new Date();
  const day = (now.getHours() * 60 + now.getMinutes()) / 1440;
  const start = new Date(now.getFullYear(), 0, 1).getTime();
  const year = (now.getTime() - start) / (new Date(now.getFullYear() + 1, 0, 1).getTime() - start);
  return { name: "Today", value: `${Math.floor(day * 100)}%`, note: `Year ${Math.floor(year * 100)}%`, level: day };
});

// Prayer: the time left to the next one. The times are asked again only when the next one has passed, at most once a minute.
let times: Awaited<ReturnType<typeof readPrayers>> | null = null;
let asked = 0;
let askedFor = ""; // the city and method the kept times were asked with
export const prayerWidget = scene("prayer", "Prayer", "#5ee6a8", 1000, async () => {
  const wanted = `${getSetting("weatherCity")}|${getSetting("prayerMethod")}`;
  // Ask again when a setting changed, or (at most once a minute) when the times are used up.
  if (wanted !== askedFor || ((!times || times.next.at <= Date.now()) && Date.now() - asked > 60_000)) {
    askedFor = wanted; // remember what was asked
    asked = Date.now();
    times = await readPrayers().catch(() => null);
  }
  if (!times) return { name: "Prayer", value: "--", note: "No times yet", level: 0 };
  const minutes = Math.max(0, Math.ceil((times.next.at - Date.now()) / 60_000));
  // The sun is highest when the prayer is near (measured over six hours).
  return { name: times.next.name, value: minutes >= 60 ? `${Math.floor(minutes / 60)}h ${minutes % 60}m` : `${minutes}m`, note: times.next.text, level: 1 - minutes / 360 };
});

// Network: download speed, with upload under the name. The sun shows the speed beside the fastest seen.
let before: { down: number; up: number; at: number } | null = null;
let best = 10_000;
export const networkWidget = scene("network", "Network", "#64d2ff", 1000, async () => {
  const [down, up] = await invoke<[number, number]>("net_bytes");
  const at = performance.now();
  const seconds = before ? (at - before.at) / 1000 : 0;
  const speed = seconds ? Math.max(0, down - before!.down) / seconds : 0;
  const sent = seconds ? Math.max(0, up - before!.up) / seconds : 0;
  before = { down, up, at };
  best = Math.max(best, speed);
  return { name: "Network", value: speedText(speed), note: `\u2191 ${speedText(sent)}`, level: speed / best };
});