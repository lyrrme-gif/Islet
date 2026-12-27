// taskbar.ts: the Islet taskbar: a Start button, the open apps and a clock on a glass bar with a water edge.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { currentMonitor, cursorPosition, getCurrentWindow, LogicalSize, PhysicalPosition } from "@tauri-apps/api/window"; // this window and the screen
import { getSetting, onSettingChange } from "../settingsStore"; // the chosen look
import { makeGlass } from "./glass"; // the glass and its water
import { card as shape } from "./shapes"; // the pill's shape

type Win = { id: number; title: string; path: string; icon: string | null; front: boolean }; // one open window
const card = document.getElementById("card")!;
const own = getCurrentWindow();
const look = String(getSetting("taskbarLook")); // glass, transparent or frost
document.body.className = "bar";
onSettingChange((id) => { if (id.startsWith("taskbar") && id !== "taskbarOn") location.reload(); }); // another look: draw again
const canvas = document.body.insertBefore(document.createElement("canvas"), card); // the glass sits behind
canvas.width = innerWidth * devicePixelRatio; canvas.height = innerHeight * devicePixelRatio;
const glass = makeGlass(canvas, look === "frost", look === "transparent");
glass.shape(shape);

card.innerHTML = '<button class="start" title="Start" aria-label="Start"><svg viewBox="0 0 20 20" fill="currentColor"><path d="M2 2h7.500v7.500H2zM10.500 2H18v7.500h-7.500zM2 10.500h7.500V18H2zM10.500 10.500H18V18h-7.500z"/></svg></button><div class="apps"></div><button class="more" title="Tray icons">⌃</button><button class="tray" title="Wi-Fi, sound, battery"></button><time></time>';
card.querySelector<HTMLElement>(".start")!.onclick = () => void invoke("taskbar_start");
card.oncontextmenu = (e) => { e.preventDefault(); if (!(e.target as Element).closest(".apps")) void invoke("taskbar_settings"); }; // right click beside the apps: Islet's settings
const tray = card.querySelector<HTMLElement>(".tray")!;
// Open one of Islet's panels above a button, or close it when it is already open.
async function panel(name: "quick" | "tray", button: HTMLElement): Promise<void> {
  if (localStorage.getItem("islet-panel") === name) { localStorage.setItem("islet-panel", ""); await invoke("taskbar_panel", { place: null }); return; }
  localStorage.setItem("islet-panel", name);
  const at = await own.outerPosition(), r = devicePixelRatio, box = button.getBoundingClientRect();
  const wide = name === "quick" ? 320 : 240, high = name === "quick" ? 340 : 160;
  const x = Math.min(at.x / r + box.left + box.width / 2 - wide / 2, at.x / r + innerWidth - wide);
  await invoke("taskbar_panel", { place: [x, at.y / r - high + 4, wide, high] });
}
localStorage.setItem("islet-panel", "");
tray.onclick = () => void panel("quick", tray);
const more = card.querySelector<HTMLElement>(".more")!;
more.onclick = () => void panel("tray", more);
const line = (path: string) => `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">${path}</svg>`; // one thin icon
// The three small icons, as the PC is now.
async function status(): Promise<void> {
  const s = await invoke<{ volume: number; muted: boolean; wifi: boolean | null; battery: number | null }>("controls_get").catch(() => null);
  if (!s) return;
  const wifi = line('<path d="M3 8a10 10 0 0 1 14 0M6 11.5a6 6 0 0 1 8 0M10 15h.01"/>' + (s.wifi === false ? '<path d="M3 3l14 14"/>' : ""));
  const sound = line('<path d="M3 8h3l4-4v12l-4-4H3z"/>' + (s.muted || s.volume === 0 ? '<path d="M13 8l4 4M17 8l-4 4"/>' : '<path d="M13 7a4 4 0 0 1 0 6"/>'));
  const battery = s.battery === null ? "" : line(`<rect x="2" y="6" width="14" height="8" rx="2"/><path d="M18 9v2"/><path stroke-width="4" stroke-linecap="butt" d="M4 10h${(s.battery / 10).toFixed(1)}"/>`);
  tray.innerHTML = wifi + sound + battery;
  tray.title = `Sound ${s.muted ? "muted" : s.volume + "%"}${s.battery === null ? "" : ", battery " + s.battery + "%"}`;
}
void status();
window.setInterval(() => void status(), 4000);

let closing = 0, opening = 0, open = false; // waiting times for the preview, is it showing?
// Show the preview above one app button (after a short rest on it).
function peek(button: HTMLElement, windows: Win[], menu?: object): void {
  clearTimeout(closing); clearTimeout(opening);
  opening = window.setTimeout(async () => {
    localStorage.setItem("islet-peek-menu", JSON.stringify(menu ?? null));
    localStorage.setItem("islet-peek", JSON.stringify(windows.map((w) => ({ id: w.id, title: w.title }))));
    const at = await own.outerPosition(), r = devicePixelRatio, box = button.getBoundingClientRect();
    localStorage.setItem("islet-peek-stamp", String(Date.now())); // tell the preview to redraw
    const wide = Math.max(1, windows.length) * 224 + 8, x = Math.max(8, at.x / r + box.left + box.width / 2 - wide / 2);
    const high = menu ? 56 : 168;
    await invoke("taskbar_peek", { place: [x, at.y / r - high + 4, wide, high], ids: menu ? [] : windows.map((w) => w.id) });
    open = true;
  }, menu || open ? 0 : 400); // already open: switch at once, as Windows does
}
// Close it, unless the cursor went onto it.
function unpeek(): void {
  clearTimeout(opening);
  closing = window.setTimeout(() => { if (localStorage.getItem("islet-peek-over") !== "1") { void invoke("taskbar_peek", { place: null, ids: [] }); open = false; } }, 200);
}
localStorage.setItem("islet-peek-over", "0");

const size = { small: 32, medium: 40, large: 48 }[String(getSetting("taskbarSize")) as "small"] ?? 40; // one button, page units
const align = String(getSetting("taskbarAlign")); // left, center or full
document.body.style.setProperty("--button", size + "px");
card.style.justifyContent = align === "full" ? "center" : "";
for (const [id, part] of [["taskbarStart", ".start"], ["taskbarStatus", ".tray"], ["taskbarClock", "time"]]) if (getSetting(id) === "off") card.querySelector<HTMLElement>(part)!.style.display = "none";

const apps = card.querySelector<HTMLElement>(".apps")!, clock = card.querySelector("time")!;

let width = 0; // the window's width now
// Fit the window to its buttons, centred at the bottom of the free screen, and give the glass the desktop behind it.
async function place(): Promise<void> {
  const want = Math.ceil(card.querySelector<HTMLElement>(".start")!.offsetWidth + apps.scrollWidth + tray.offsetWidth + clock.offsetWidth + card.querySelector<HTMLElement>(".more")!.offsetWidth) + 100; // plus gaps and edges
  if (want === width) return;
  width = want;
  const screen_ = await currentMonitor();
  if (!screen_) return;
  const scale = screen_.scaleFactor, area = getSetting("taskbarHideWindows") === "on" ? { position: screen_.position, size: screen_.size } : screen_.workArea, // in the Windows bar's place, or above it
    wide = align === "full" ? area.size.width / scale : Math.min(want, area.size.width / scale);
  await own.setSize(new LogicalSize(wide, 76));
  const x = align === "left" ? area.position.x : Math.round(area.position.x + (area.size.width - wide * scale) / 2), y = Math.round(area.position.y + area.size.height - 76 * scale);
  await own.setPosition(new PhysicalPosition(x, y));
  glass.move(x, y);
  await glass.shoot();
}

// An icon shrunk smoothly to exactly the screen dots it covers, so it has no rough edges.
function picture(source: string): HTMLCanvasElement {
  const out = document.createElement("canvas"), side = Math.round((size - 14) * devicePixelRatio); // the button minus its padding
  out.width = out.height = side;
  const image = new Image();
  image.onload = () => void createImageBitmap(image, { resizeWidth: side, resizeHeight: side, resizeQuality: "high" }).then((small) => out.getContext("2d")!.drawImage(small, 0, 0));
  image.src = source;
  return out;
}

type Pin = { name: string; open: string; path: string; icon: string | null }; // a pinned app
type Saved = { added: Pin[]; hidden: string[]; order: string[] }; // your own pins, removed ones, the dragged order
const saved = (): Saved => ({ added: [], hidden: [], order: [], ...JSON.parse(localStorage.getItem("islet-taskbar-pins") ?? "{}") });
let windowsPins: Pin[] = []; // what the Windows taskbar has pinned
const loadPins = async () => { windowsPins = await invoke<Pin[]>("taskbar_pins").catch(() => windowsPins); };
void loadPins(); window.setInterval(() => void loadPins(), 30000);
let shown = ""; // what the bar shows now
const order: number[] = []; // windows stay where they first appeared
async function refresh(): Promise<void> {
  clock.textContent = new Date().toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  const windows = await invoke<Win[]>("taskbar_windows").catch(() => null);
  if (!windows) return;
  windows.forEach((w) => { if (!order.includes(w.id)) order.push(w.id); });
  windows.sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
  const mem = saved(), on = String(getSetting("taskbarPins")) === "on";
  const pins = on ? [...windowsPins.filter((p) => !mem.hidden.includes((p.path || p.open).toLowerCase())), ...mem.added] : [];
  const keyOf = (w: Win) => (w.path || String(w.id)).toLowerCase();
  const keys = [...new Set([...pins.map((p) => (p.path || p.open).toLowerCase()), ...windows.map(keyOf)])]; // pinned first, then the other open apps
  const rank = (k: string) => (mem.order.includes(k) ? mem.order.indexOf(k) : mem.order.length + keys.indexOf(k));
  const sorted = [...keys].sort((a, b) => rank(a) - rank(b));
  const now = JSON.stringify([sorted, windows.map((w) => [w.id, w.title, w.front]), pins.length]);
  if (now !== shown) {
    shown = now;
    apps.replaceChildren(...sorted.map((key) => { // one button per app
      const pin = pins.find((p) => (p.path || p.open).toLowerCase() === key);
      const mine = windows.filter((w) => keyOf(w) === key), w = mine.find((m) => m.front) ?? mine[0];
      const name = w?.title ?? pin!.name, icon = w?.icon ?? pin?.icon;
      const button = document.createElement("button");
      button.setAttribute("aria-label", name); // text from another app: never as HTML
      button.classList.toggle("front", !!w?.front);
      button.classList.toggle("open", !!w);
      if (icon) button.append(picture(icon)); else button.textContent = name.slice(0, 1);
      button.onmouseenter = () => { if (w) peek(button, mine); else button.title = name; };
      button.onmouseleave = unpeek;
      button.onclick = () => {
        if (!w) void invoke("shortcut_open", { target: pin!.open });
        else if (mine.length > 1) peek(button, mine); // several windows: pick one in the preview
        else void invoke("taskbar_activate", { id: w.id }).then(refresh);
      };
      button.oncontextmenu = (e) => { e.preventDefault(); peek(button, mine, { key, pinned: !!pin, app: { name: pin?.name ?? name, open: pin?.open ?? w!.path, path: w?.path ?? pin!.path, icon: icon ?? null } }); };
      button.draggable = true; // drag to reorder
      button.ondragstart = (e) => e.dataTransfer!.setData("text/plain", key);
      button.ondragover = (e) => e.preventDefault();
      button.ondrop = (e) => {
        e.preventDefault();
        const moved = e.dataTransfer!.getData("text/plain"), order = sorted.filter((k) => k !== moved);
        if (!sorted.includes(moved)) return;
        order.splice(sorted.indexOf(key), 0, moved);
        localStorage.setItem("islet-taskbar-pins", JSON.stringify({ ...saved(), order }));
        void refresh();
      };
      return button;
    }));
  }
  await place();
}
void refresh();
window.setInterval(() => void refresh(), 700);
window.addEventListener("resize", () => glass.fit());
window.setInterval(() => void glass.shoot(), 5000); // follow a changed wallpaper
// The water edge: the glass swells toward the cursor (always on for the bar).
async function followCursor(): Promise<void> {
  for (;;) {
    const busy = glass.pointer(await cursorPosition().catch(() => null));
    await new Promise((done) => setTimeout(done, busy ? 16 : 120));
  }
}
void followCursor();
// A full screen app (a video, a game) gets the whole screen.
window.setInterval(async () => { document.body.style.visibility = (await invoke<boolean>("foreground_fullscreen").catch(() => false)) ? "hidden" : ""; }, 500);
