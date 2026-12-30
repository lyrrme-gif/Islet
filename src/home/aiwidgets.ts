// aiwidgets.ts: two Home widgets: PC and Speed test.
import { invoke } from "@tauri-apps/api/core";
import type { Widget } from "./widgets";

// One element with a class and plain text.
function el(tag: string, cls: string, text = ""): HTMLElement {
  const e = document.createElement(tag);
  e.className = cls;
  e.textContent = text;
  return e;
}
// A tap that the island does not also take.
function onTap(e: HTMLElement, run: () => void): void {
  e.addEventListener("click", (event) => {
    event.stopPropagation();
    run();
  });
}
// The three sizes every one of these has.
const shape = (id: string, label: string, build: () => HTMLElement, setActive?: (on: boolean) => void): Widget => ({
  id,
  label,
  build,
  setActive,
  sizes: [{ id: "small", cols: 1, rows: 1 }, { id: "medium", cols: 2, rows: 1 }, { id: "big", cols: 2, rows: 2 }],
  limits: { minCols: 1, minRows: 1, maxCols: 3, maxRows: 2 },
});

// ---- PC: three rings ----
let pcBox: HTMLElement;
let pcTimer = 0;
// A ring filled to "percent" in its own colour; it turns red when nearly full.
function ring(name: string, percent: number): string {
  const colour = percent >= 90 ? "#ff453a" : name === "CPU" ? "#8d96ff" : name === "RAM" ? "#3fd6e0" : "#4f9dff";
  return `<div class="ai-ring"><svg viewBox="0 0 40 40"><circle cx="20" cy="20" r="16"/><circle cx="20" cy="20" r="16" pathLength="100" stroke-dasharray="${percent} 100" style="stroke:${colour};color:${colour}"/><text x="20" y="23.5">${percent}</text></svg><span>${name}</span></div>`;
}
// Read the numbers and draw.
async function paintPc(): Promise<void> {
  const text = await invoke<string>("pc_stats").catch(() => "");
  const cpu = Number(/Processor: (\d+)/.exec(text)?.[1] ?? 0);
  const mem = /Memory: ([\d.]+) of ([\d.]+)/.exec(text);
  const disk = /Disk C: (\d+) GB free of (\d+)/.exec(text);
  pcBox.innerHTML = ring("CPU", cpu) + ring("RAM", mem ? Math.round((100 * +mem[1]) / +mem[2]) : 0) + ring("Disk", disk ? Math.round(100 - (100 * +disk[1]) / +disk[2]) : 0);
}
export const pcWidget = shape("pc", "PC", () => (pcBox = el("div", "ai-pc")), (on) => {
  clearInterval(pcTimer);
  if (!on) return;
  void paintPc();
  pcTimer = window.setInterval(() => void paintPc(), 3000);
});

// ---- Speed test: tap to run, tap again to stop ----
const SPEED_KEY = "islet.speedLast";
let speedJob = 0;
let speedRuns = 0;
// Set by the widget when it is built: show the newest result again (a voice speed test may have changed it).
let speedRest = (): void => {};
export const speedWidget = shape("speed", "Speed", () => {
  const box = el("div", "ai-tap ai-speed");
  const big = el("b", "ai-big");
  const unit = el("span", "ai-dim");
  const more = el("span", "ai-more");
  box.append(big, unit, more);
  // Show the last result, or the invitation.
  const rest = () => {
    const last = JSON.parse(localStorage.getItem(SPEED_KEY) ?? "null");
    box.dataset.busy = "off";
    big.textContent = last ? String(Math.round(last.down)) : "Go";
    unit.textContent = last ? "Mbps down" : "Speed test";
    more.textContent = last ? `↑ ${Math.round(last.up)} · ${Math.round(last.ping)} ms` : "Tap to measure";
  };
  const run = async (mine: number) => {
    const part = (name: string, size = 0) => invoke<number>("speed_part", { part: name, size });
    const step = (text: string) => {
      big.textContent = "···";
      unit.textContent = text;
    };
    box.dataset.busy = "on";
    more.textContent = "Tap to stop";
    try {
      step("Ping");
      const ping = await part("ping");
      if (speedJob !== mine) return;
      step("Downloading");
      const down = await part("down");
      if (speedJob !== mine) return;
      big.textContent = String(Math.round(down));
      unit.textContent = "Uploading";
      const up = await part("up", Math.round(down * 250000));
      if (speedJob !== mine) return;
      localStorage.setItem(SPEED_KEY, JSON.stringify({ ping, down, up }));
      speedJob = 0;
      rest();
    } catch {
      if (speedJob !== mine) return;
      speedJob = 0;
      rest();
      more.textContent = "Failed. Tap to retry";
    }
  };
  onTap(box, () => {
    if (speedJob) {
      speedJob = 0;
      invoke("speed_stop").catch(() => {});
      rest();
    } else {
      speedJob = ++speedRuns;
      void run(speedJob);
    }
  });
  rest();
  speedRest = () => { if (box.dataset.busy !== "on") rest(); };
  return box;
}, (on) => {
  if (on) speedRest();
});

