// size.ts: each desktop widget comes in three sizes. The window grows and the page is zoomed by the same amount.
import { cursorPosition, getCurrentWindow, LogicalSize } from "@tauri-apps/api/window"; // this window
import { getCurrentWebview } from "@tauri-apps/api/webview"; // the page inside it

const FACTORS = { S: 0.75, M: 1, L: 1.4 }; // how big each size is
type Size = keyof typeof FACTORS;
const key = `islet-desk-size-${location.hash.slice(1)}`; // where this widget's size is saved
const saved = (): Size => { const s = localStorage.getItem(key); return s === "S" || s === "L" ? s : "M"; }; // M when nothing is saved

// Before the widget draws: give the window and the page the saved size.
export async function applySize(): Promise<void> {
  if (location.hash === "#music") return musicSize(); // the music widget has three layouts, not three zooms
  const size = saved(), f = FACTORS[size];
  const window_ = getCurrentWindow(), view = getCurrentWebview();
  const scale = await window_.scaleFactor(), now = await window_.innerSize(); // the size now, in screen dots
  const base = JSON.parse(sessionStorage.getItem(key) ?? "null") ?? { w: now.width / scale, h: now.height / scale }; // the M size, kept over reloads
  sessionStorage.setItem(key, JSON.stringify(base));
  await view.setZoom(f); // words and shapes
  await window_.setSize(new LogicalSize(base.w * f, base.h * f)); // the window
  await new Promise((done) => setTimeout(done, 150)); // let the page take its new size
}

// The curved handle in the bottom right corner, as on a phone: drag it and the widget follows, let go and it settles on S, M or L.
export function addHandle(): void {
  const music = location.hash === "#music"; // its handle picks a layout and a height
  const grip = document.body.appendChild(document.createElement("i"));
  grip.className = "grip"; grip.title = "Drag to resize";
  grip.onpointerdown = async (down) => {
    if (music && down.button === 0) return dragMusic(grip, down);
    if (down.button !== 0) return;
    grip.setPointerCapture(down.pointerId); // keep hearing the mouse outside the window
    const own = getCurrentWindow(), view = getCurrentWebview(), base = JSON.parse(sessionStorage.getItem(key)!) as { w: number; h: number };
    const scale = await own.scaleFactor(), from = await cursorPosition(), start = FACTORS[saved()]; // where the drag began
    let f: number = start, busy = false, held = true;
    grip.onpointermove = async (move) => {
      if (busy || !held || !(move.buttons & 1)) return; // one change at a time, button down
      busy = true;
      const now = await cursorPosition();
      f = Math.max(FACTORS.S, Math.min(FACTORS.L, start + (now.x - from.x) / scale / base.w)); // follow the mouse, between S and L
      await view.setZoom(f); await own.setSize(new LogicalSize(base.w * f, base.h * f));
      busy = false;
    };
    grip.onpointerup = grip.onpointercancel = () => { // settle on the nearest size
      held = false;
      const near = (Object.keys(FACTORS) as Size[]).sort((a, b) => Math.abs(FACTORS[a] - f) - Math.abs(FACTORS[b] - f))[0];
      localStorage.setItem(key, near);
      void view.setZoom(FACTORS[near]).then(() => own.setSize(new LogicalSize(base.w * FACTORS[near], base.h * FACTORS[near]))); // snap, no reload
    };
  };
}
// ---- Music: small = the cover, medium = the player, big = player + lyrics, as tall as you drag it ----
type Look = "small" | "medium" | "big";
const LOOK = "islet-desk-music-look", TALL = "islet-desk-music-tall", WIDE = "islet-desk-music-wide"; // where the choice is saved
const savedLook = (): Look => { const s = localStorage.getItem(LOOK); return s === "small" || s === "medium" ? s : "big"; }; // big when nothing is saved
const tallness = (h: number) => Math.max(280, Math.min(640, h || 280)); // the lowest and highest big widget
const wideness = (w: number) => Math.max(360, Math.min(760, w || 360)); // the narrowest and widest big widget
const box = (look: Look, tall: number, wide: number): [number, number] => look === "small" ? [170, 170] : look === "medium" ? [290, 180] : [wideness(wide), tallness(tall)]; // window size of a look

// Before the widget draws: the saved layout and its window size.
async function musicSize(): Promise<void> {
  const look = savedLook();
  document.documentElement.dataset.size = look; // live.ts and widget.css read it
  await getCurrentWebview().setZoom(1); // layouts are never zoomed
  await getCurrentWindow().setSize(new LogicalSize(...box(look, Number(localStorage.getItem(TALL)), Number(localStorage.getItem(WIDE)))));
  await new Promise((done) => setTimeout(done, 150)); // let the page take its new size
}

// Drag the corner: the width picks the layout (and widens the big one), the height adds lyric lines.
async function dragMusic(grip: HTMLElement, down: PointerEvent): Promise<void> {
  grip.setPointerCapture(down.pointerId); // keep hearing the mouse outside the window
  let held = true, busy = false, look = savedLook(), tall = tallness(Number(localStorage.getItem(TALL))), broad = wideness(Number(localStorage.getItem(WIDE)));
  grip.onpointerup = grip.onpointercancel = () => { // let go: save
    held = false;
    localStorage.setItem(LOOK, look); localStorage.setItem(TALL, String(tall)); localStorage.setItem(WIDE, String(broad));
  };
  const own = getCurrentWindow(), scale = await own.scaleFactor(), from = await cursorPosition(), [w, h] = box(look, tall, broad); // where it began
  grip.onpointermove = async (move) => {
    if (busy || !held || !(move.buttons & 1)) return; // one change at a time
    busy = true;
    const now = await cursorPosition(), wide = w + (now.x - from.x) / scale, high = h + (now.y - from.y) / scale; // the size asked for
    look = wide < 230 ? "small" : wide < 325 ? "medium" : "big";
    if (look === "big") { tall = tallness(Math.round(high)); broad = wideness(Math.round(wide)); }
    document.documentElement.dataset.size = look; // the layout changes while dragging
    await own.setSize(new LogicalSize(...box(look, tall, broad)));
    busy = false;
  };
}