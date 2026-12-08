// Bring in the state (the remembered mode) and the Mode type from state.ts.
import { state, type Mode } from "./state";
// Bring in the spring builder and its type from spring.ts.
import { createSpring, type Spring } from "./spring";

// How the spring feels. Stiffness 300 + damping 26 = fast, with a small bounce past the target (about 3 percent of the distance) before it settles. Change these two numbers to tune it.
const SPRING = { stiffness: 300, damping: 26 };

// The smallest width or height we accept in setSize, in pixels. Smaller than this is not a useful island (and the bounce could push it below zero).
const MIN_SIZE = 10;

// A size in pixels: how wide, how tall, and how round the corners are.
type Size = { width: number; height: number; radius: number };

// The three springs of the island: one per number that changes. They use the same settings, so they move together.
type Springs = { width: Spring; height: Spring; radius: Spring };

// The island's box and its springs. Both are filled in initNotch. Before that they are null (= not ready yet).
let island: HTMLElement | null = null;
// The springs, filled in initNotch.
let springs: Springs | null = null;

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
  // The closed pill: its width and height.
  const width = cssPx("--notch-w");
  const height = cssPx("--notch-h");
  // The closed corner is half of the smaller side, so the short ends are half circles (a pill).
  return { width, height, radius: Math.min(width, height) / 2 };
}

// Point the three springs at the size of a mode. They start moving from wherever they are now, keeping their speed.
function moveTo(mode: Mode): void {
  // If initNotch has not run yet there is nothing to move, so stop here.
  if (!springs) return;
  // The size we want.
  const size = sizeOf(mode);
  // Tell each spring its new target.
  springs.width.setTarget(size.width);
  springs.height.setTarget(size.height);
  springs.radius.setTarget(size.radius);
}

// The ONE function that makes the screen match a mode. Nothing else is allowed to change how the island looks.
function applyMode(mode: Mode): void {
  // If initNotch has not run yet there is no island, so stop here.
  if (!island) return;
  // Write the mode into the box's "data-mode" attribute. The size does not use it, but it is handy for CSS later (for example to show the tab content only when open).
  island.dataset.mode = mode;
  // Start the springs moving to this mode's size.
  moveTo(mode);
}

// Change the remembered mode AND update the screen, always together, so the two can never disagree.
function setMode(mode: Mode): void {
  // First update the memory.
  state.mode = mode;
  // Then update the screen from the memory.
  applyMode(state.mode);
}

// Flip the island: if it is closed make it open, otherwise make it closed.
function toggle(): void {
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
  // Which two CSS variables hold this mode's size.
  const [widthName, heightName] = mode === "open" ? ["--notch-open-w", "--notch-open-h"] : ["--notch-w", "--notch-h"];
  // Write the new numbers on the page root. style.css stays the home of the START sizes, this only changes them while the page runs.
  document.documentElement.style.setProperty(widthName, `${width}px`);
  document.documentElement.style.setProperty(heightName, `${height}px`);
  // Aim the springs again. If the island is in the mode that changed, it springs to the new size (even in the middle of another movement). If not, nothing visible happens now.
  applyMode(state.mode);
}

// Get the island ready. main.ts calls this once, with the pill's box.
export function initNotch(el: HTMLElement): void {
  // Remember the box so the other functions can reach it.
  island = el;
  // The size the island has at the start (closed).
  const start = sizeOf(state.mode);
  // Build the three springs. Each one starts exactly at the start size and, on every frame, writes its number onto the box. Math.max(0, ...) keeps a size from ever going below zero during the bounce.
  springs = {
    width: createSpring(SPRING, (v) => { el.style.width = `${Math.max(0, v)}px`; }, start.width),
    height: createSpring(SPRING, (v) => { el.style.height = `${Math.max(0, v)}px`; }, start.height),
    radius: createSpring(SPRING, (v) => { el.style.borderRadius = `${Math.max(0, v)}px`; }, start.radius),
  };
  // Show the starting mode (closed) on the screen right away.
  applyMode(state.mode);
  // Every click on the island flips it between closed and open.
  el.addEventListener("click", toggle);
}
