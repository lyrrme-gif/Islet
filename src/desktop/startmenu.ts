// Islet's Start menu: pinned apps, folders, all apps and power.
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

type Pin = string | string[]; // one pinned app, or a folder of them
let byList = false; // "All" shown as a list instead of categories
let dragged = -1; // the pin being dragged
let leaving = ""; // the app being dragged out of an open folder
let from = new DOMRect(); // where the open folder's button is, so it can grow from there and shrink back
const EASE = "cubic-bezier(0.22, 1, 0.36, 1)"; // the island's speed curve: fast, then slower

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

// The pins whose apps still exist (folder numbers count in this list).
const shownPins = () => pins().filter((pin) => known([pin].flat()).length);

// Change one folder: "put" says what takes its place in the pins. Then the folder closes.
function change(index: number, put: (folder: string[]) => Pin[]): void {
  const list = shownPins();
  list.splice(index, 1, ...put([list[index]].flat()));
  closeFolder();
  save(list);
}
// What is left of a folder without one app: still a folder, a single app, or nothing.
const without = (folder: string[], path: string): Pin[] => {
  const rest = folder.filter((p) => p !== path);
  return rest.length > 1 ? [rest] : rest;
};
const takeOut = (index: number, path: string) => change(index, (folder) => [...without(folder, path), path]); // the app sits next to its old folder

// Our own small right-click menu at the cursor.
function choices(event: MouseEvent, items: [string, () => void][]): void {
  const box = byId("context");
  box.replaceChildren(...items.map(([label, run]) => {
    const button = document.createElement("button");
    button.textContent = label;
    button.onclick = () => { box.hidden = true; run(); };
    return button;
  }));
  box.hidden = false;
  box.style.left = `${Math.min(event.clientX, innerWidth - box.offsetWidth - 8)}px`; // stay inside the window
  box.style.top = `${Math.min(event.clientY, innerHeight - box.offsetHeight - 8)}px`;
}

// The open folder's box, moved and shrunk onto its button.
function atButton(box: HTMLElement): string {
  const to = box.getBoundingClientRect();
  const x = from.x + from.width / 2 - to.x - to.width / 2; // how far the button is, sideways
  const y = from.y + from.height / 2 - to.y - to.height / 2; // and up or down
  return `translate(${x}px, ${y}px) scale(${from.width / to.width})`;
}
// Open the folder: it grows out of the clicked button.
function showFolder(button: HTMLElement, items: HTMLElement[]): void {
  const shade = byId("folder");
  const box = shade.firstElementChild as HTMLElement;
  shade.getAnimations({ subtree: true }).forEach((a) => a.cancel()); // stop a closing one
  from = button.getBoundingClientRect();
  box.replaceChildren(...items);
  shade.hidden = false;
  shade.animate([{ backgroundColor: "transparent" }, {}], { duration: 260, easing: EASE }); // the dimming fades in
  box.animate([{ transform: atButton(box), opacity: 0 }, { transform: "none", opacity: 1 }], { duration: 260, easing: EASE });
}
// Close it the other way round.
function closeFolder(): void {
  const shade = byId("folder");
  const box = shade.firstElementChild as HTMLElement;
  if (shade.hidden || box.getAnimations().some((a) => a.id === "close")) return; // nothing to close
  shade.animate([{}, { backgroundColor: "transparent" }], { duration: 180, fill: "forwards" });
  const shrink = box.animate([{ transform: "none", opacity: 1 }, { transform: atButton(box), opacity: 0 }], { duration: 180, easing: "ease-in", fill: "forwards" });
  shrink.id = "close";
  shrink.onfinish = () => { shade.hidden = true; shade.getAnimations({ subtree: true }).forEach((a) => a.cancel()); };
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
    byId("folder").hidden = true; // no animation: the menu is redrawn
    save(has ? list.map((pin) => (Array.isArray(pin) ? pin.filter((p) => p !== path) : pin === path ? [] : pin)).filter((pin) => pin.length) : [...list, path]);
  };
  return button;
}

// The apps behind some paths.
const known = (paths: string[]) => paths.flatMap((path) => apps.filter((app) => app[1] === path));

// A button showing the first four icons, opening all of them. "index" is its place in the pins (-1 = a category).
function group(list: App[], index = -1): HTMLButtonElement {
  const button = document.createElement("button");
  button.className = "app";
  button.title = list.map((app) => app[0]).join(", ");
  const mini = document.createElement("span");
  mini.className = "mini";
  mini.append(...list.slice(0, 4).map((app) => icon(app[1])));
  button.append(mini);
  button.onclick = () => showFolder(button, list.map((app) => {
    const inside = tile(app);
    if (index < 0) return inside; // a category: nothing to take out
    inside.draggable = true; // drag it outside the box to take it out
    inside.ondragstart = () => (leaving = app[1]);
    inside.ondragend = () => (leaving = "");
    inside.oncontextmenu = (event) => choices(event, [
      ["Take out of folder", () => takeOut(index, app[1])],
      ["Unpin", () => change(index, (folder) => without(folder, app[1]))],
    ]);
    return inside;
  }));
  return button;
}

// A pinned button that can be dragged onto another one to make a folder.
function pinned(pin: Pin, index: number, list: Pin[]): HTMLButtonElement {
  const button = Array.isArray(pin) ? group(known(pin), index) : tile(known([pin])[0]);
  if (Array.isArray(pin)) button.oncontextmenu = (event) => choices(event, [
    ["Ungroup", () => change(index, (folder) => folder)], // the apps stay pinned, one by one
    ["Remove folder", () => change(index, () => [])], // unpins them all
  ]);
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

// Fill the menu.
function draw(): void {
  const shown = shownPins(); // skip apps that are gone
  byId("pins").replaceChildren(...shown.map((pin, i) => pinned(pin, i, shown)));
  byId("view").textContent = `View: ${byList ? "List" : "Category"}`;
  const all = byId("all");
  if (byList) {
    all.className = "grid";
    all.replaceChildren(...apps.map(tile));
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
  byId("folder").hidden = byId("menu").hidden = byId("context").hidden = true;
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
}

document.addEventListener("contextmenu", (event) => event.preventDefault()); // no browser menu
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") getCurrentWindow().hide().catch(console.warn); // close
});
byId("view").onclick = () => { byList = !byList; draw(); };
byId("folder").onclick = (event) => { if (event.target === byId("folder")) closeFolder(); }; // click outside the box
byId("folder").ondragover = (event) => event.preventDefault(); // allow the drop
byId("folder").ondrop = (event) => {
  if (!leaving || event.target !== byId("folder")) return; // only a drop outside the box
  const index = shownPins().findIndex((pin) => Array.isArray(pin) && pin.includes(leaving));
  if (index >= 0) takeOut(index, leaving);
};
document.addEventListener("pointerdown", (event) => { if (!byId("context").contains(event.target as Node)) byId("context").hidden = true; }); // click elsewhere closes the right-click menu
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