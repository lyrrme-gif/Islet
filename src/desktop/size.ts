// size.ts: each desktop widget comes in three sizes. The window grows and the page is zoomed by the same amount.
import { cursorPosition, getCurrentWindow, LogicalSize } from "@tauri-apps/api/window"; // this window
import { getCurrentWebview } from "@tauri-apps/api/webview"; // the page inside it

const FACTORS = { S: 0.75, M: 1, L: 1.4 }; // how big each size is
type Size = keyof typeof FACTORS;
const key = `islet-desk-size-${location.hash.slice(1)}`; // where this widget's size is saved
const saved = (): Size => { const s = localStorage.getItem(key); return s === "S" || s === "L" ? s : "M"; }; // M when nothing is saved

// Before the widget draws: give the window and the page the saved size.
export async function applySize(): Promise<void> {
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
  const grip = document.body.appendChild(document.createElement("i"));
  grip.className = "grip"; grip.title = "Drag to resize";
  grip.onpointerdown = async (down) => {
    if (down.button !== 0) return;
    grip.setPointerCapture(down.pointerId); // keep hearing the mouse outside the window
    const own = getCurrentWindow(), view = getCurrentWebview(), base = JSON.parse(sessionStorage.getItem(key)!) as { w: number; h: number };
    const scale = await own.scaleFactor(), from = await cursorPosition(), start = FACTORS[saved()]; // where the drag began
    let f: number = start, busy = false, held = true;
    grip.onpointermove = async () => {
      if (busy || !held) return; // one change at a time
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
      location.reload(); // draw again, sharp, at that size
    };
  };
}