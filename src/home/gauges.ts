// gauges.ts: the system widgets (CPU, RAM, Battery, Disk, Network). Small = a ring with the number, wider = a card with a graph.
import { invoke } from "@tauri-apps/api/core"; // call Rust commands
import { el, widget } from "./islandwidgets"; // the shared widget frame
import { speedText } from "../engineTools/views"; // turns bytes into "2.4 MB/s"

// What one reading gives: the big words, a small line, how full (0 to 1) and one or two graph values (0 to 1 each, or whole numbers for the network).
type Look = { value: string; note: string; level: number; points: number[] };

// The PC facts as one text. CPU, RAM and Disk ask at the same moment, so they share one answer for 2 seconds.
let facts: Promise<string> | null = null; // the last question
let factsAt = 0; // when it was asked
function pcText(): Promise<string> {
  if (!facts || Date.now() - factsAt > 2000) { facts = invoke<string>("pc_stats"); factsAt = Date.now(); } // too old: ask again
  return facts; // the shared answer
}

// Our own small icons, drawn with lines.
const ICONS: Record<string, string> = {
  cpu: '<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>', // a chip
  ram: '<rect x="2" y="7" width="20" height="9" rx="2"/><path d="M7 16v3M12 16v3M17 16v3"/>', // a memory stick
  battery: '<rect x="2" y="7" width="17" height="10" rx="3"/><path d="M22 10v4"/>', // a battery
  disk: '<rect x="3" y="5" width="18" height="14" rx="3"/><path d="M7 15h.01M11 15h.01"/>', // a drive
  network: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c4 5 4 13 0 18M12 3c-4 5-4 13 0 18"/>', // a globe
};
const icon = (id: string): string => `<svg class="gg-icon" viewBox="0 0 24 24">${ICONS[id]}</svg>`; // one icon

// Make one gauge widget.
function gauge(id: string, label: string, color: string, every: number, read: () => Promise<Look>) {
  let box: HTMLElement; // the widget's box
  const history: number[][] = []; // the last 30 readings, one list per reading
  const paint = async (): Promise<void> => {
    const look = await read(); // ask for the numbers
    box.querySelectorAll(".gg-value").forEach((e) => (e.textContent = look.value)); // the number, in the ring and on the card
    box.querySelector(".gg-note")!.textContent = look.note; // the small line (textContent: a device name comes from outside)
    box.querySelector<SVGElement>(".gg-fill")!.style.strokeDasharray = `${Math.max(0, Math.min(1, look.level)) * 100} 100`; // fill the ring
    history.push(look.points); // remember this reading
    if (history.length > 30) history.shift(); // keep 30
    const top = id === "network" ? Math.max(10_000, ...history.flat()) : 1; // the network scales to its fastest reading
    box.querySelectorAll("polyline").forEach((line, i) => {
      line.setAttribute("points", history.map((r, x) => `${((x + 30 - history.length) * 100) / 29},${38 - ((r[i] ?? 0) / top) * 36}`).join(" ")); // newest on the right
    });
  };
  return widget(id, label, () => {
    const lines = id === "network" ? "<polyline/><polyline class=\"gg-second\"/>" : "<polyline/>"; // network draws download and upload
    box = el("div", `gg gg-${id}`, `<div class="gg-ring"><svg viewBox="0 0 40 40"><circle cx="20" cy="20" r="17"/><circle class="gg-fill" cx="20" cy="20" r="17" pathLength="100"/></svg>${icon(id)}<b class="gg-value">--</b></div><div class="gg-card"><div class="gg-head">${icon(id)}<span>${label}</span><b class="gg-value">--</b></div><span class="gg-note"></span><svg class="gg-graph" viewBox="0 0 100 40" preserveAspectRatio="none">${lines}</svg></div>`);
    box.style.setProperty("--tint", color); // this widget's colour
    return box;
  }, every, () => void paint().catch(() => {})); // no answer: keep what is shown
}

// Processor use.
export const cpuWidget = gauge("cpu", "CPU", "#22c7e0", 3000, async () => {
  const part = Number(/Processor: (\d+)/.exec(await pcText())?.[1] ?? 0) / 100; // percent busy
  return { value: `${Math.round(part * 100)}%`, note: "", level: part, points: [part] };
});

// Memory use.
export const ramWidget = gauge("ram", "RAM", "#ff9f0a", 3000, async () => {
  const found = /Memory: ([\d.]+) of ([\d.]+)/.exec(await pcText()); // used and total
  const part = found ? +found[1] / +found[2] : 0; // the part in use
  return { value: `${Math.round(part * 100)}%`, note: found ? `${found[1]} of ${found[2]} GB` : "", level: part, points: [part] };
});

// Battery, and the first Bluetooth device that reports its own.
export const batteryWidget = gauge("battery", "Battery", "#f5a623", 10_000, async () => {
  const pc = await (navigator as unknown as { getBattery?: () => Promise<{ level: number; charging: boolean }> }).getBattery?.(); // this PC
  const devices = await invoke<{ name: string; percent: number }[]>("bluetooth_batteries").catch(() => []); // other devices
  const note = devices[0] ? `${devices[0].name} ${devices[0].percent}%` : pc?.charging ? "Charging" : "";
  return { value: pc ? `${Math.round(pc.level * 100)}%` : "--", note, level: pc?.level ?? 0, points: [pc?.level ?? 0] };
});

// Free room on C:.
export const diskWidget = gauge("disk", "Disk", "#ffc53d", 60_000, async () => {
  const found = /Disk C: (\d+) GB free of (\d+)/.exec(await pcText()); // free and total
  const used = found ? 1 - +found[1] / +found[2] : 0; // the part in use
  return { value: found ? `${found[1]} GB` : "--", note: found ? `free of ${found[2]} GB` : "", level: used, points: [used] };
});

// Network speed: download is the big number, upload the small line.
let before: { down: number; up: number; at: number } | null = null; // the counters of the last reading
export const networkWidget = gauge("network", "Network", "#4da3ff", 1000, async () => {
  const [down, up] = await invoke<[number, number]>("net_bytes"); // bytes since Windows started
  const at = performance.now(); // this moment
  const seconds = before && at - before.at < 3000 ? (at - before.at) / 1000 : 0; // a long gap would give a wrong average
  const got = seconds ? Math.max(0, down - before!.down) / seconds : 0; // bytes per second in
  const sent = seconds ? Math.max(0, up - before!.up) / seconds : 0; // bytes per second out
  before = { down, up, at }; // keep for next time
  return { value: `\u2193 ${speedText(got)}`, note: `\u2191 ${speedText(sent)}`, level: 0, points: [got, sent] };
});