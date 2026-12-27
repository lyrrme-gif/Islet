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
  glass.shape((c) => { c.beginPath(); c.roundRect(0, 0, innerWidth, innerHeight, 24); c.fill(); }); // the whole window, round corners
}

type App = [name: string, path: string]; // one installed app
let apps: App[] = []; // every app
const icons = new Map<string, Promise<string | null>>(); // icons already asked for
const byId = (id: string) => document.getElementById(id)!; // find an element
const search = byId("search") as HTMLInputElement; // the search box

type Pin = string | string[]; // one pinned app, or a folder of them
let byList = false; // "All" shown as a list instead of categories
let dragged = -1; // the pin being dragged

// Guess a category from the app's name.
const KINDS: [string, RegExp][] = [
  ["Games", /steam|epic|game|fc ?\d|slayer|knight|spider|funkin|minecraft|riot|valorant|ubisoft|ea |roblox|animania/i],
  ["Developer", /code|git|python|node|rust|studio|terminal|powershell|command|cmd|android|docker/i],
  ["Social", /discord|whatsapp|telegram|teams|zoom|messenger|outlook|mail/i],
  ["Media", /spotify|vlc|media|obs|photo|paint|camera|music|video|capcut/i],
  ["Web", /brave|chrome|edge|firefox|opera/i],
  ["Office", /word|excel|powerpoint|onenote|office|notepad|pdf/i],
];

function pins(): Pin[] {
  try { return JSON.parse(localStorage.getItem("islet-start-pins") ?? "[]"); } catch { return []; } // broken or blocked = none
}
function save(list: Pin[]): void {
  try { localStorage.setItem("islet-start-pins", JSON.stringify(list)); } catch { /* not saved */ }
  draw();
}

// Start an app (or open a place) and close the menu.
function open(target: string): void {
  invoke("shortcut_open", { target }).catch(console.warn);
  getCurrentWindow().hide().catch(console.warn);
}

// The picture of one app.
function icon(path: string): HTMLImageElement {
  const picture = document.createElement("img");
  picture.alt = "";
  if (!icons.has(path)) icons.set(path, invoke<string | null>("start_icon", { target: path }).catch(() => null)); // ask once
  icons.get(path)!.then((url) => { if (url) picture.src = url; });
  return picture;
}

// One app button: icon only, the name shows as a tip. Right click pins or unpins.
function tile([name, path]: App): HTMLButtonElement {
  const button = document.createElement("button");
  button.className = "app";
  button.title = name;
  button.append(icon(path));
  button.onclick = () => open(path);
  button.oncontextmenu = () => {
    const list = pins();
    const has = list.some((pin) => [pin].flat().includes(path));
    byId("folder").hidden = true;
    save(has ? list.map((pin) => (Array.isArray(pin) ? pin.filter((p) => p !== path) : pin === path ? [] : pin)).filter((pin) => pin.length) : [...list, path]);
  };
  return button;
}

// The apps behind some paths.
const known = (paths: string[]) => paths.flatMap((path) => apps.filter((app) => app[1] === path));

// A button showing the first four icons, opening all of them.
function group(list: App[]): HTMLButtonElement {
  const button = document.createElement("button");
  button.className = "app";
  button.title = list.map((app) => app[0]).join(", ");
  const mini = document.createElement("span");
  mini.className = "mini";
  mini.append(...list.slice(0, 4).map((app) => icon(app[1])));
  button.append(mini);
  button.onclick = () => {
    byId("folder").firstElementChild!.replaceChildren(...list.map(tile));
    byId("folder").hidden = false;
  };
  return button;
}

// A pinned button that can be dragged onto another one to make a folder.
function pinned(pin: Pin, index: number, list: Pin[]): HTMLButtonElement {
  const button = Array.isArray(pin) ? group(known(pin)) : tile(known([pin])[0]);
  button.draggable = true;
  button.ondragstart = () => (dragged = index);
  button.ondragover = (event) => event.preventDefault(); // allow the drop
  button.ondrop = () => {
    if (dragged < 0 || dragged === index) return;
    const both = [list[index], list[dragged]].flat();
    save(list.map((old, i) => (i === index ? both : old)).filter((_, i) => i !== dragged));
    dragged = -1;
  };
  return button;
}

// Fill the menu from the search text.
function draw(): void {
  const text = search.value.trim().toLowerCase();
  const shown = pins().filter((pin) => known([pin].flat()).length); // skip apps that are gone
  byId("pins").hidden = byId("head").hidden = !!text;
  byId("pins").replaceChildren(...shown.map((pin, i) => pinned(pin, i, shown)));
  byId("view").textContent = `View: ${byList ? "List" : "Category"}`;
  const all = byId("all");
  all.style.height = text ? "auto" : "";
  all.style.flex = text ? "1" : "";
  if (text || byList) {
    all.className = "grid";
    all.replaceChildren(...apps.filter(([name]) => name.toLowerCase().includes(text)).map(tile));
    return;
  }
  all.className = "tiles";
  const sorted = new Map<string, App[]>();
  for (const app of apps) {
    const kind = KINDS.find(([, words]) => words.test(app[0]))?.[0] ?? "Other";
    sorted.set(kind, [...(sorted.get(kind) ?? []), app]);
  }
  all.replaceChildren(...[...sorted].map(([kind, list]) => {
    const box = group(list);
    box.className = "tile";
    box.title = kind;
    box.append(kind); // the category's name
    return box;
  }));
}

// Each time the menu opens: a fresh list.
async function refresh(): Promise<void> {
  search.value = "";
  byId("folder").hidden = byId("menu").hidden = true;
  const list = await invoke<App[]>("list_apps");
  apps = list.filter(([name]) => !/documentation|readme|read me|elamigos|application verifier|website|help$/i.test(name)); // not real apps
  // A list left in a file replaces the pins once; its apps (Store apps, Steam links) join the list.
  try {
    const seed = await invoke<string>("start_seed");
    if (seed) {
      const { pins: wanted, extra } = JSON.parse(seed) as { pins: Pin[]; extra: App[] };
      localStorage.setItem("islet-start-pins", JSON.stringify(wanted));
      localStorage.setItem("islet-start-extra", JSON.stringify(extra));
    }
    const extra = JSON.parse(localStorage.getItem("islet-start-extra") ?? "[]") as App[];
    const names = new Set(extra.map((app) => app[0].toLowerCase()));
    apps = [...apps.filter((app) => !names.has(app[0].toLowerCase())), ...extra].sort((a, b) => a[0].localeCompare(b[0]));
  } catch (error) { console.warn("start pins", error); }
  // First time only: start with the same apps as the Windows taskbar.
  try {
    if (localStorage.getItem("islet-start-pins") === null) {
      const bar = await invoke<{ name: string }[]>("taskbar_pins");
      const paths = bar.flatMap((pin) => apps.filter((app) => app[0].toLowerCase() === pin.name.toLowerCase()).map((app) => app[1]));
      if (paths.length) localStorage.setItem("islet-start-pins", JSON.stringify(paths));
    }
  } catch { /* no pins then */ }
  draw();
  search.focus();
}

document.addEventListener("contextmenu", (event) => event.preventDefault()); // no browser menu
search.oninput = draw;
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") getCurrentWindow().hide().catch(console.warn); // close
  if (event.key === "Enter" && search.value.trim()) byId("all").querySelector("button")?.click(); // first result
});
byId("view").onclick = () => { byList = !byList; draw(); };
byId("folder").onclick = (event) => { if (event.target === byId("folder")) byId("folder").hidden = true; }; // click outside the box
byId("power").onclick = () => (byId("menu").hidden = !byId("menu").hidden);
document.querySelectorAll<HTMLButtonElement>("[data-open]").forEach((button) => (button.onclick = () => open(button.dataset.open!)));
document.querySelectorAll<HTMLButtonElement>("[data-power]").forEach((button) => (button.onclick = () => invoke("start_power", { action: button.dataset.power }))); // the menu itself is the second click
invoke<[string, string]>("start_user").then(([name, picture]) => {
  byId("user").textContent = name;
  (byId("face") as HTMLImageElement).src = picture;
  byId("face").hidden = !picture;
});
listen<[string, string]>("start-open", (event) => {
  paintGlass(event.payload[0]).catch(console.warn);
  refresh();
});
refresh();