// Bring in the state (the remembered mode) and the Mode type from state.ts.
import { state, type Mode } from "./state";

// The smallest width or height we accept in setSize, in pixels. Smaller than this is not a useful island.
const MIN_SIZE = 10;

// How long the island stays closed and untouched before it shrinks to the mini pill, in milliseconds. 3 minutes for now (it becomes a setting, see SETTINGS.md).
let idleDelayMs = 3 * 60 * 1000;

// The browser's number for the waiting idle timer, so we can cancel it. undefined = no timer is waiting.
let idleTimer: number | undefined;

// A size in pixels: how wide, how tall, and how round the corners are.
type Size = { width: number; height: number; radius: number };

// The island's box. It is filled in initNotch. Before that it is null (= not ready yet).
let island: HTMLElement | null = null;

// Read a size variable from style.css (for example "--notch-w") and turn its text ("200px") into a number (200).
function cssPx(name: string): number {
  // Ask the browser for the final value of the variable on the page root, then cut the "px" off.
  return parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name));
}

// Work out the size the island must have in a mode, from the CSS variables. This is the ONE place that knows how a mode becomes a size, so any size from setSize works.
function sizeOf(mode: Mode): Size {
  // The open island: its own width, height and corner variables.
  if (mode === "open") {
    // The open width and height.
    const width = cssPx("--notch-open-w");
    const height = cssPx("--notch-open-h");
    // The corner from the variable, but never bigger than half of the width or half of the height (that would be more round than a circle can be).
    return { width, height, radius: Math.min(cssPx("--notch-open-r"), width / 2, height / 2) };
  }
  // The mini pill: its own width and height variables.
  if (mode === "mini") {
    // The mini width and height.
    const miniWidth = cssPx("--notch-mini-w");
    const miniHeight = cssPx("--notch-mini-h");
    // The corner is half of the smaller side, so the ends are half circles (a small pill).
    return { width: miniWidth, height: miniHeight, radius: Math.min(miniWidth, miniHeight) / 2 };
  }
  // The closed pill: its width and height.
  const width = cssPx("--notch-w");
  const height = cssPx("--notch-h");
  // The closed corner is half of the smaller side, so the short ends are half circles (a pill).
  return { width, height, radius: Math.min(width, height) / 2 };
}

// Write the size of a mode onto the island. The CSS rule "transition" in style.css makes the browser glide to it by itself, along the speed curve.
function moveTo(mode: Mode): void {
  // If initNotch has not run yet there is nothing to move, so stop here.
  if (!island) return;
  // The size we want.
  const size = sizeOf(mode);
  // Write the three numbers. The browser animates from the old size to these.
  island.style.width = `${size.width}px`;
  island.style.height = `${size.height}px`;
  island.style.borderRadius = `${size.radius}px`;
}

// The ONE function that makes the screen match a mode. Nothing else is allowed to change how the island looks.
function applyMode(mode: Mode): void {
  // If initNotch has not run yet there is no island, so stop here.
  if (!island) return;
  // Write the mode into the box's "data-mode" attribute. The size does not use it, but it is handy for CSS later (for example to show the tab content only when open).
  island.dataset.mode = mode;
  // Start gliding to this mode's size.
  moveTo(mode);
}

// (Re)start the idle timer. First cancel the old one. Then, only if the island is closed, wait idleDelayMs and shrink to mini. In open or mini mode no timer runs.
function restartIdleTimer(): void {
  // Cancel the timer that is waiting (if none is waiting this does nothing).
  window.clearTimeout(idleTimer);
  // Forget the old timer number.
  idleTimer = undefined;
  // Only a closed island can become idle, so in any other mode stop here.
  if (state.mode !== "closed") return;
  // After the delay, shrink to the mini pill.
  idleTimer = window.setTimeout(() => setMode("mini"), idleDelayMs);
}

// Change the remembered mode AND update the screen, always together, so the two can never disagree.
function setMode(mode: Mode): void {
  // First update the memory.
  state.mode = mode;
  // Then update the screen from the memory.
  applyMode(state.mode);
  // Every mode change restarts the idle timer (it only really runs while closed).
  restartIdleTimer();
}

// Flip the island: if it is closed make it open, otherwise make it closed.
function toggle(): void {
  // A mini island does not react to clicks (only the hover wake-up brings it back), so do nothing.
  if (state.mode === "mini") return;
  // Choose the opposite mode and set it.
  setMode(state.mode === "closed" ? "open" : "closed");
}

// Give the island a custom size. mode says WHICH size to change: "open" (the big one) or "closed" (the small one). Example: setSize("open", 600, 240).
export function setSize(mode: Mode, width: number, height: number): void {
  // Refuse sizes that make no sense (not a number, infinite, or too small), with a clear message in the console.
  if (!Number.isFinite(width) || !Number.isFinite(height) || width < MIN_SIZE || height < MIN_SIZE) {
    // Stop with an error that tells exactly what was wrong.
    throw new Error(`setSize needs a width and a height of at least ${MIN_SIZE}px, got ${width} x ${height}`);
  }
  // Which two CSS variables hold this mode's size: the open ones, the mini ones, or the closed ones.
  const [widthName, heightName] = mode === "open" ? ["--notch-open-w", "--notch-open-h"] : mode === "mini" ? ["--notch-mini-w", "--notch-mini-h"] : ["--notch-w", "--notch-h"];
  // Write the new numbers on the page root. style.css stays the home of the START sizes, this only changes them while the page runs.
  document.documentElement.style.setProperty(widthName, `${width}px`);
  document.documentElement.style.setProperty(heightName, `${height}px`);
  // Write the size again. If the island is in the mode that changed, it glides to the new size (even in the middle of another movement). If not, nothing visible happens now.
  applyMode(state.mode);
}

// Change how long the island waits (closed and untouched) before it shrinks to the mini pill. Example: setIdleDelay(5000) = 5 seconds, good for testing.
export function setIdleDelay(ms: number): void {
  // Refuse numbers that make no sense (not a number, infinite, or under 100 ms), with a clear message.
  if (!Number.isFinite(ms) || ms < 100) throw new Error(`setIdleDelay needs at least 100 milliseconds, got ${ms}`);
  // Remember the new delay.
  idleDelayMs = ms;
  // Start counting again with the new delay.
  restartIdleTimer();
}

// Wake the island up: if it is the mini pill, go back to the closed (idle-full) island. In any other mode nothing happens.
function wake(): void {
  // Only the mini pill can be woken, so in any other mode stop here.
  if (state.mode !== "mini") return;
  // Go back to closed. setMode also restarts the idle timer, so the island can shrink again later.
  setMode("closed");
}

// Get the island ready. main.ts calls this once, with the pill's box.
export function initNotch(el: HTMLElement): void {
  // Remember the box so the other functions can reach it.
  island = el;
  // Show the starting mode (closed) on the screen right away.
  applyMode(state.mode);
  // The island starts closed, so start counting towards idle.
  restartIdleTimer();
  // Every click on the island flips it between closed and open.
  el.addEventListener("click", toggle);
  // When the cursor touches the island (hover, no click needed), a mini island wakes up.
  el.addEventListener("mouseenter", wake);
}
