// gallery.ts: the window that shows every desktop widget, live, and adds it by a button or by dragging it out.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { cursorPosition, getCurrentWindow } from "@tauri-apps/api/window"; // this window and the mouse on the screen
import { getSetting, setSetting } from "../settingsStore"; // the switches
import { CATALOG, PLAIN, STYLES } from "./catalog"; // every widget
import { LIVE } from "./live"; // the moving widgets
import { SKINS } from "./rainmeter"; // the see-through skins

// Width and height of each widget's window (the same numbers as deskwidgets.rs).
const SIZES: Record<string, [number, number]> = { music: [360, 230], prayer: [420, 180], day: [660, 240], visualizer: [660, 200] };
const card = document.getElementById("card")!; // the panel
document.body.className = "gallery"; // its look
card.innerHTML = '<header><h2>Widgets <small>drag one to the desktop</small></h2><label title="Off: the glass takes one picture of a live wallpaper instead of following it. Lighter on the PC."><input type="checkbox" class="live"> Glass follows live wallpaper</label><label title="On: the music widget plays the wallpaper video behind its glass. Smoother, but more work for the graphics chip."><input type="checkbox" class="video"> Smooth live glass (video)</label><label title="Hide the wave while an app is in front."><input type="checkbox" class="wave"> Wave on desktop only</label><label title="The glass edge swells toward the cursor like water."><input type="checkbox" class="water"> Water edge</label><button class="close" aria-label="Close">\u2715</button></header><ul></ul>';
card.querySelector("header")!.addEventListener("mousedown", (e) => { if (!(e.target as Element).closest("button, label")) void getCurrentWindow().startDragging(); }); // move it by the top
card.querySelector<HTMLElement>(".close")!.onclick = () => void invoke("desktop_widget", { kind: "gallery", on: false }); // close
const live = card.querySelector<HTMLInputElement>(".live")!; // the "Live glass" switch
live.checked = getSetting("deskGlassLive") === "on";
live.onchange = () => setSetting("deskGlassLive", live.checked ? "on" : "off"); // the widgets hear this at once
const video = card.querySelector<HTMLInputElement>(".video")!; // the video / pictures switch
video.checked = getSetting("deskGlassVideo") === "on";
video.onchange = () => setSetting("deskGlassVideo", video.checked ? "on" : "off"); // the widgets hear this at once
const wave = card.querySelector<HTMLInputElement>(".wave")!; // the wave's "Desktop only" switch
wave.checked = getSetting("waveVisibility") === "desktop";
wave.onchange = () => setSetting("waveVisibility", wave.checked ? "desktop" : "always"); // the wave hears this at once
const water = card.querySelector<HTMLInputElement>(".water")!; // the water edge switch
water.checked = getSetting("deskGlassWater") === "on";
water.onchange = () => setSetting("deskGlassWater", water.checked ? "on" : "off"); // the widgets hear this at once
const list = card.querySelector("ul")!; // the tiles
void getCurrentWindow().listen<boolean>("desk-held", ({ payload }) => document.body.classList.toggle("held", payload)); // a widget is held: get out of sight

// A small live copy of one widget.
function preview(box: HTMLElement, kind: string, style: string): void {
  const [w, h] = SIZES[kind], scale = Math.min(320 / w, 180 / h, 1); // fit the tile
  const face = box.appendChild(document.createElement("div")); // the copy, at full size then shrunk
  face.className = `face ${kind} look-${style}`;
  face.style.cssText = `width:${w - 16}px;height:${h - 16}px;scale:${scale}`;
  (SKINS[kind] ?? LIVE[kind])?.(face);
}

const shows: (() => void)[] = []; // every tile's button, to refresh them together
// The tabs: one per look. A click shows the card widgets in that look; the plain ones stay under "Default".
const tabs = card.insertBefore(document.createElement("div"), list);
tabs.className = "looks";
function pick(style: string): void {
  list.querySelectorAll<HTMLElement>("li[data-look]").forEach((li) => { li.hidden = li.dataset.look !== "plain" && li.dataset.look !== style; });
  tabs.querySelectorAll("button").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.look === style)));
}
for (const [style, title] of STYLES) {
  const tab = tabs.appendChild(document.createElement("button"));
  tab.textContent = title; tab.dataset.look = style; tab.onclick = () => pick(style);
}
// Every tile: the card widgets once per look, then the plain ones once.
const plain = CATALOG.filter((r) => PLAIN.includes(r[1])), cards = CATALOG.filter((r) => !PLAIN.includes(r[1]));
const tiles = [...STYLES.flatMap(([style]) => cards.map((row) => [style, row] as const)), ...plain.map((row) => ["plain", row] as const)];
for (const [style, [id, kind, name, about]] of tiles) {
  if (style === "plain" && kind === plain[0][1]) list.appendChild(document.createElement("h3")).textContent = "Default";
  const look = `deskStyle_${kind}`; // its look setting
  const tile = list.appendChild(document.createElement("li"));
  tile.dataset.look = style;
  tile.innerHTML = `<div class="stage"></div><footer><div><b>${name}</b><span>${about}</span></div><button></button></footer>`;
  const stage = tile.querySelector<HTMLElement>(".stage")!, button = tile.querySelector("button")!;
  preview(stage, kind, style);
  const mine = () => getSetting(id) === "on" && (style === "plain" || getSetting(look) === style); // is this very tile on the desktop?
  const show = () => { button.textContent = mine() ? "Remove" : getSetting(id) === "on" ? "Use this" : "Add"; tile.dataset.on = String(mine()); };
  shows.push(show);
  button.onclick = () => { if (mine()) setSetting(id, "off"); else { setSetting(look, style); setSetting(id, "on"); } shows.forEach((f) => f()); }; // the island window hears this and opens or closes it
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
    setSetting(look, style);
    setSetting(id, "on");
    shows.forEach((f) => f());
  };
  stage.onpointercancel = () => stage.classList.remove("dragging");
}
pick("glass"); // the tab shown first
