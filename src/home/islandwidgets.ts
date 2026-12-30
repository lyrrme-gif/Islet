// islandwidgets.ts: the Top apps Home widget, and the small frame other widgets are made with.
// Call Rust commands.
import { invoke } from "@tauri-apps/api/core";
// What a widget is.
import type { Widget } from "./widgets";
import type { TopApps } from "../engineTools/views";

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