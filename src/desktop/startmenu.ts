// Islet's Start menu: pinned apps, all apps, search and power.
import { invoke } from "@tauri-apps/api/core"; // call Rust
import { listen } from "@tauri-apps/api/event"; // hear Rust
import { getCurrentWindow } from "@tauri-apps/api/window"; // this window

import { makeGlass } from "./glass"; // the island's glass

// One canvas and glass drawer per look, made when first needed.
const panes: Record<string, { canvas: HTMLCanvasElement; glass: ReturnType<typeof makeGlass> }> = {};

// Draw the island's glass over the screenshot taken just before the menu opened.
async function paintGlass(look: string): Promise<void> {
  if (!panes[look]) {
    const canvas = document.body.appendChild(document.createElement("canvas"));
    panes[look] = { canvas, glass: makeGlass(canvas, look === "frost", false, "start_picture") };
  }
  for (const [name, pane] of Object.entries(panes)) pane.canvas.hidden = name !== look; // show only this look
  const { glass } = panes[look];
  const at = await getCurrentWindow().outerPosition(); // where the window is on the screen
  glass.move(at.x, at.y);
  await glass.shoot();
  glass.fit(); // full size
  glass.shape((c) => { c.beginPath(); c.roundRect(0, 0, innerWidth, innerHeight, 8); c.fill(); }); // the whole window, Windows' corners
}

type App = [name: string, path: string]; // one installed app
let apps: App[] = []; // every app
const icons = new Map<string, Promise<string | null>>(); // icons already asked for
const byId = (id: string) => document.getElementById(id)!; // find an element
const search = byId("search") as HTMLInputElement; // the search box

// The pinned paths, saved on this PC.
function pins(): string[] {
  try { return JSON.parse(localStorage.getItem("islet-start-pins") ?? "[]"); } catch { return []; } // broken or blocked = none
}

// Start an app and close the menu.
function open(target: string): void {
  invoke("shortcut_open", { target }).catch(console.warn);
  getCurrentWindow().hide().catch(console.warn);
}

// One app button. Right click pins or unpins it.
function tile([name, path]: App): HTMLButtonElement {
  const button = document.createElement("button");
  button.className = "app";
  button.title = name;
  const picture = document.createElement("img");
  picture.alt = "";
  const label = document.createElement("span");
  label.textContent = name;
  button.append(picture, label);
  if (!icons.has(path)) icons.set(path, invoke<string | null>("shortcut_icon", { target: path }).catch(() => null)); // ask once
  icons.get(path)!.then((url) => { if (url) picture.src = url; });
  button.onclick = () => open(path);
  button.oncontextmenu = () => {
    const list = pins();
    const next = list.includes(path) ? list.filter((p) => p !== path) : [...list, path];
    try { localStorage.setItem("islet-start-pins", JSON.stringify(next)); } catch { /* not saved */ }
    draw();
  };
  return button;
}

// Fill both lists from the search text.
function draw(): void {
  const text = search.value.trim().toLowerCase();
  const found = apps.filter(([name]) => name.toLowerCase().includes(text));
  const pinned = text ? [] : pins().flatMap((path) => apps.filter((app) => app[1] === path));
  byId("pins").replaceChildren(...pinned.map(tile));
  byId("all").replaceChildren(...found.map(tile));
  byId("pinTitle").hidden = byId("pins").hidden = pinned.length === 0;
  byId("allTitle").textContent = text ? "Results" : "All (right-click an app to pin it)";
}

// Each time the menu opens: look, name, a fresh list.
async function refresh(): Promise<void> {
  search.value = "";
  const list = await invoke<App[]>("list_apps");
  apps = list.filter(([name]) => !/documentation|readme|read me|elamigos|application verifier|website|help$/i.test(name)); // not real apps
  // First time only: start with the same apps as the Windows taskbar.
  try {
    if (localStorage.getItem("islet-start-pins") === null) {
      const bar = await invoke<{ name: string }[]>("taskbar_pins");
      const paths = bar.flatMap((pin) => apps.filter((app) => app[0].toLowerCase() === pin.name.toLowerCase()).map((app) => app[1]));
      if (paths.length) localStorage.setItem("islet-start-pins", JSON.stringify(paths));
    }
  } catch { /* no pins then */ }
  draw();
  document.querySelector("main")!.scrollTop = 0;
  search.focus();
}

document.addEventListener("contextmenu", (event) => event.preventDefault()); // no browser menu
search.oninput = draw;
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") getCurrentWindow().hide().catch(console.warn); // close
  if (event.key === "Enter" && search.value.trim()) byId("all").querySelector("button")?.click(); // first result
});
document.querySelectorAll<HTMLButtonElement>("[data-open]").forEach((button) => (button.onclick = () => open(button.dataset.open!)));
// Power buttons ask once more: the first click arms, the second does it.
document.querySelectorAll<HTMLButtonElement>("[data-power]").forEach((button) => {
  const words = button.textContent;
  button.onclick = () => {
    if (button.textContent !== words) return void invoke("start_power", { action: button.dataset.power });
    button.textContent = "Sure?";
    setTimeout(() => (button.textContent = words), 3000);
  };
});
listen<[string, string]>("start-open", (event) => {
  paintGlass(event.payload[0]).catch(console.warn);
  byId("user").textContent = event.payload[1];
  refresh();
});
refresh();