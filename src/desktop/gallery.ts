// gallery.ts: the window that shows every desktop widget, live, and adds it by a button or by dragging it out.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { cursorPosition, getCurrentWindow } from "@tauri-apps/api/window"; // this window and the mouse on the screen
import { getSetting, setSetting } from "../settingsStore"; // the switches
import { CATALOG } from "./catalog"; // every widget
import { LIVE } from "./live"; // the moving widgets
import { GLASSY } from "./shapes"; // the glass widgets
import { SKINS } from "./rainmeter"; // the see-through skins

// Width and height of each widget's window (the same numbers as deskwidgets.rs).
const SIZES: Record<string, [number, number]> = { clock: [240, 290], music: [360, 230], system: [280, 140], time: [420, 260], stack: [220, 420], calendar: [280, 300], date: [170, 190], week: [420, 110], orb: [220, 220], weather: [240, 180], battery: [200, 210], todo: [280, 320], notes: [260, 240], progress: [300, 180], focus: [220, 250], day: [660, 240], words: [300, 260], halo: [260, 260], visualizer: [660, 200] };
const card = document.getElementById("card")!; // the panel
document.body.className = "gallery"; // its look
card.innerHTML = '<header><h2>Widgets <small>drag one to the desktop</small></h2><button class="close" aria-label="Close">\u2715</button></header><ul></ul>';
card.querySelector("header")!.addEventListener("mousedown", (e) => { if (!(e.target as Element).closest("button")) void getCurrentWindow().startDragging(); }); // move it by the top
card.querySelector<HTMLElement>(".close")!.onclick = () => void invoke("desktop_widget", { kind: "gallery", on: false }); // close
const list = card.querySelector("ul")!; // the tiles
void getCurrentWindow().listen<boolean>("desk-held", ({ payload }) => document.body.classList.toggle("held", payload)); // a widget is held: get out of sight

// A small live copy of one widget.
function preview(box: HTMLElement, kind: string): void {
  const [w, h] = SIZES[kind], scale = Math.min(320 / w, 180 / h, 1); // fit the tile
  const face = box.appendChild(document.createElement("div")); // the copy, at full size then shrunk
  face.className = `face ${kind}`;
  face.style.cssText = `width:${w - 16}px;height:${h - 16}px;scale:${scale}`;
  if (kind in SKINS) return SKINS[kind](face); // see-through skin
  const glass = GLASSY[kind];
  if (!glass) { // a card widget
    face.classList.add("plate");
    if (kind === "clock") face.textContent = new Date().toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" }); // its digits
    else LIVE[kind]?.(face);
    return;
  }
  face.innerHTML = glass.html(new Date()); // the words
  face.style.padding = "22px";
  const canvas = face.appendChild(document.createElement("canvas")); // the glass shapes, drawn as pale white
  canvas.width = w * 2; canvas.height = h * 2; canvas.style.cssText = `position:absolute;left:-8px;top:-8px;width:${w}px;height:${h}px;opacity:0.4`;
  const c = canvas.getContext("2d")!;
  c.scale(2, 2); c.fillStyle = c.strokeStyle = "#fff";
  const [ow, oh] = [window.innerWidth, window.innerHeight]; // the shapes measure the window: lend them the widget's size
  Object.assign(window, { innerWidth: w, innerHeight: h });
  glass.paint(c, new Date());
  Object.assign(window, { innerWidth: ow, innerHeight: oh });
}

for (const [id, kind, name, about] of CATALOG) { // one tile per widget
  const tile = list.appendChild(document.createElement("li"));
  tile.innerHTML = `<div class="stage"></div><footer><div><b>${name}</b><span>${about}</span></div><button></button></footer>`;
  const stage = tile.querySelector<HTMLElement>(".stage")!, button = tile.querySelector("button")!;
  preview(stage, kind);
  const show = () => { const on = getSetting(id) === "on"; button.textContent = on ? "Remove" : "Add"; tile.dataset.on = String(on); };
  button.onclick = () => { setSetting(id, getSetting(id) === "on" ? "off" : "on"); show(); }; // the island window hears this and opens or closes it
  show();
  // Drag the preview out of this window and let go: the widget appears there.
  let from = [0, 0]; // where the press began
  stage.onpointerdown = (e) => {
    if (e.button !== 0 || getSetting(id) === "on") return; // already on the desktop: drag it there
    stage.setPointerCapture(e.pointerId); // keep hearing the mouse outside the window
    stage.classList.add("dragging");
    from = [e.clientX, e.clientY]; // where the press began
    void invoke("desk_hold"); // hide the menu while it is carried
  };
  stage.onpointerup = async (e) => {
    if (!stage.classList.contains("dragging")) return;
    stage.classList.remove("dragging");
    if (Math.hypot(e.clientX - from[0], e.clientY - from[1]) < 12) return; // only a click: nothing (the hidden menu is no place to miss)
    const at = await cursorPosition(), [w, h] = SIZES[kind]; // where the mouse is, in screen dots
    localStorage.setItem(`islet-desk-${kind}`, JSON.stringify({ x: Math.round(at.x - (w / 2) * devicePixelRatio), y: Math.round(at.y - (h / 2) * devicePixelRatio) })); // the widget reads this when it opens
    setSetting(id, "on");
    show();
  };
  stage.onpointercancel = () => stage.classList.remove("dragging");
}
