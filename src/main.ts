// Bring in initNotch (makes the island work) and setSize (gives it a custom size) from notch.ts.
import { initNotch, setSize, setIdleDelay } from "./notch";
// Bring in initIdle (fills the idle look with the real date, clock hands and battery level) from idle.ts.
import { initIdle } from "./idle";

// Bring in initClickThrough (tells Rust where the island is, so clicks pass through the empty parts of the window) from clickthrough.ts.
import { initClickThrough } from "./clickthrough";

// Find the container box (id "app") that index.html gave us.
const app = document.querySelector<HTMLDivElement>("#app");
// Find the pill box (id "notch") inside it.
const notch = document.querySelector<HTMLDivElement>("#notch");

// If any box is missing, something is wrong with index.html, so stop with a clear message.
if (!app || !notch) throw new Error("Box #app or #notch not found in index.html");

// Start the island: from now on a click opens and closes it.
initNotch(notch);
// Start the idle look: from now on the date, the clock hands and the battery ring show real values.
initIdle();
// Start click-through: from now on Rust knows where the island is, and clicks next to it reach the apps below the window.
initClickThrough(notch);

// Developer helper: put setSize and setIdleDelay on the page's "window" under the name "notch", so you can type them in the browser console (press F12). Examples: notch.setSize("open", 600, 240) and notch.setIdleDelay(5000)
(window as unknown as { notch: { setSize: typeof setSize; setIdleDelay: typeof setIdleDelay } }).notch = { setSize, setIdleDelay };
