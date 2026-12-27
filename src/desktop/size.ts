// size.ts: each desktop widget comes in three sizes. The window grows and the page is zoomed by the same amount.
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window"; // this window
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

// The button's letter, and a click to the next size.
export const sizeName = saved;
export function nextSize(): void {
  const order: Size[] = ["S", "M", "L"];
  localStorage.setItem(key, order[(order.indexOf(saved()) + 1) % 3]);
  location.reload(); // draw again at the new size
}