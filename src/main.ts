// Bring in initNotch (makes the island work) and setSize (gives it a custom size) from notch.ts.
import { initNotch, setSize, setIdleDelay } from "./notch";
// Bring in the frame-rate readout helper from fps.ts.
import { initFpsMeter } from "./fps";
// Bring in initIdle (fills the idle look with the real date, clock hands and battery level) from idle.ts.
import { initIdle } from "./idle";

// Find the container box (id "app") that index.html gave us.
const app = document.querySelector<HTMLDivElement>("#app");
// Find the pill box (id "notch") inside it.
const notch = document.querySelector<HTMLDivElement>("#notch");
// Find the small readout box (id "fps") where the frame rate is shown.
const fps = document.querySelector<HTMLDivElement>("#fps");

// If any box is missing, something is wrong with index.html, so stop with a clear message.
if (!app || !notch || !fps) throw new Error("Box #app, #notch or #fps not found in index.html");

// Start the island: from now on a click opens and closes it.
initNotch(notch);
// Start the frame-rate readout: from now on a click also measures the frames.
initFpsMeter(notch, fps);
// Start the idle look: from now on the date, the clock hands and the battery ring show real values.
initIdle();

// Developer helper: put setSize and setIdleDelay on the page's "window" under the name "notch", so you can type them in the browser console (press F12). Examples: notch.setSize("open", 600, 240) and notch.setIdleDelay(5000)
(window as unknown as { notch: { setSize: typeof setSize; setIdleDelay: typeof setIdleDelay } }).notch = { setSize, setIdleDelay };
