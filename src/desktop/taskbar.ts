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
onSettingChange((id) => { if (id === "taskbarLook") location.reload(); }); // another look: draw again
const canvas = document.body.insertBefore(document.createElement("canvas"), card); // the glass sits behind
canvas.width = innerWidth * devicePixelRatio; canvas.height = innerHeight * devicePixelRatio;
const glass = makeGlass(canvas, look === "frost", look === "transparent");
glass.shape(shape);

card.innerHTML = '<button class="start" title="Start" aria-label="Start"><svg viewBox="0 0 20 20" fill="currentColor"><path d="M2 2h7.500v7.500H2zM10.500 2H18v7.500h-7.500zM2 10.500h7.500V18H2zM10.500 10.500H18V18h-7.500z"/></svg></button><div class="apps"></div><button class="tray" title="Wi-Fi, sound, battery"></button><time></time>';
card.querySelector<HTMLElement>(".start")!.onclick = () => void invoke("taskbar_start");
const tray = card.querySelector<HTMLElement>(".tray")!;
tray.onclick = () => void invoke("taskbar_quick"); // Windows' own panel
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

let closing = 0, opening = 0; // waiting times for the preview
// Show the preview above one app button (after a short rest on it).
function peek(button: HTMLElement, windows: Win[]): void {
  clearTimeout(closing); clearTimeout(opening);
  opening = window.setTimeout(async () => {
    localStorage.setItem("islet-peek", JSON.stringify(windows.map((w) => ({ id: w.id, title: w.title }))));
    const at = await own.outerPosition(), r = devicePixelRatio, box = button.getBoundingClientRect();
    const wide = windows.length * 224 + 16, x = Math.max(8, at.x / r + box.left + box.width / 2 - wide / 2);
    await invoke("taskbar_peek", { place: [x, at.y / r - 164, wide, 168] });
  }, 350);
}
// Close it, unless the cursor went onto it.
function unpeek(): void {
  clearTimeout(opening);
  closing = window.setTimeout(() => { if (localStorage.getItem("islet-peek-over") !== "1") void invoke("taskbar_peek", { place: null }); }, 400);
}
localStorage.setItem("islet-peek-over", "0");

const apps = card.querySelector<HTMLElement>(".apps")!, clock = card.querySelector("time")!;

let width = 0; // the window's width now
// Fit the window to its buttons, centred at the bottom of the free screen, and give the glass the desktop behind it.
async function place(): Promise<void> {
  const want = Math.ceil(card.querySelector<HTMLElement>(".start")!.offsetWidth + apps.scrollWidth + tray.offsetWidth + clock.offsetWidth) + 88; // plus gaps and edges
  if (want === width) return;
  width = want;
  const screen_ = await currentMonitor();
  if (!screen_) return;
  const scale = screen_.scaleFactor, area = screen_.workArea, wide = Math.min(want, area.size.width / scale);
  await own.setSize(new LogicalSize(wide, 76));
  const x = Math.round(area.position.x + (area.size.width - wide * scale) / 2), y = Math.round(area.position.y + area.size.height - 76 * scale);
  await own.setPosition(new PhysicalPosition(x, y));
  glass.move(x, y);
  await glass.shoot();
}

// An icon shrunk smoothly to exactly the screen dots it covers, so it has no rough edges.
function picture(source: string): HTMLCanvasElement {
  const out = document.createElement("canvas"), side = Math.round(26 * devicePixelRatio); // 26 = the button minus its padding
  out.width = out.height = side;
  const image = new Image();
  image.onload = () => void createImageBitmap(image, { resizeWidth: side, resizeHeight: side, resizeQuality: "high" }).then((small) => out.getContext("2d")!.drawImage(small, 0, 0));
  image.src = source;
  return out;
}

let shown = ""; // what the bar shows now
const order: number[] = []; // windows stay where they first appeared
async function refresh(): Promise<void> {
  clock.textContent = new Date().toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  const windows = await invoke<Win[]>("taskbar_windows").catch(() => null);
  if (!windows) return;
  windows.forEach((w) => { if (!order.includes(w.id)) order.push(w.id); });
  windows.sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
  const now = JSON.stringify(windows.map((w) => [w.id, w.title, w.front]));
  if (now !== shown) {
    shown = now;
    apps.replaceChildren(...[...new Set(windows.map((w) => w.path || String(w.id)))].map((key) => { // one button per program
      const mine = windows.filter((w) => (w.path || String(w.id)) === key), w = mine.find((m) => m.front) ?? mine[0];
      const button = document.createElement("button");
      button.setAttribute("aria-label", w.title); // text from another app: never as HTML
      button.classList.toggle("front", w.front);
      if (w.icon) button.append(picture(w.icon)); else button.textContent = w.title.slice(0, 1);
      button.onmouseenter = () => peek(button, mine);
      button.onmouseleave = unpeek;
      button.onclick = () => { if (mine.length > 1) peek(button, mine); else void invoke("taskbar_activate", { id: w.id }).then(refresh); }; // several windows: pick one in the preview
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
