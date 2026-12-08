// Bring in the state (the remembered mode) and the Mode type from state.ts.
import { state, type Mode } from "./state";
// Bring in the spring builder and its type from spring.ts.
import { createSpring, type Spring } from "./spring";

// The two ways an island can move between its states: "curve" = the CSS speed curve (Phase 3a), "spring" = our own spring (Phase 3b).
type Motion = "curve" | "spring";

// One island on the screen: its box, the way it moves, and (only for the spring kind) its spring.
type Island = { el: HTMLElement; motion: Motion; spring: Spring | null };

// How the spring feels. Stiffness 300 + damping 26 = fast, with a small bounce past the target (about 3 percent) before it settles. Change these two numbers to tune it.
const SPRING = { stiffness: 300, damping: 26 };

// The list of all islands on the page. It is filled in initNotch. They all share the ONE mode in state.ts, so they always open and close together.
const islands: Island[] = [];

// Read a size variable from style.css (for example "--notch-w") and turn its text ("200px") into a number (200).
function cssPx(name: string): number {
  // Ask the browser for the final value of the variable on the page root, then cut the "px" off.
  return parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name));
}

// Pick a number between a and b. t = 0 gives a, t = 1 gives b, t = 0.5 gives the middle. t can go past 1: that is the bounce.
function lerp(a: number, b: number, t: number): number {
  // Start at a and move t times the distance to b.
  return a + (b - a) * t;
}

// Draw an island at a given progress p (0 = fully closed, 1 = fully open) by writing its size straight onto its box.
function paint(el: HTMLElement, p: number): void {
  // Width: between the closed width and the open width (both read from style.css).
  el.style.width = `${lerp(cssPx("--notch-w"), cssPx("--notch-open-w"), p)}px`;
  // Height: between the closed height and the open height.
  el.style.height = `${lerp(cssPx("--notch-h"), cssPx("--notch-open-h"), p)}px`;
  // Corner roundness: between the closed corner and the open corner.
  el.style.borderRadius = `${lerp(cssPx("--notch-r"), cssPx("--notch-open-r"), p)}px`;
}

// Turn a mode into a progress number: open = 1, closed = 0.
function progressOf(mode: Mode): number {
  // "a ? b : c" means: if a is true use b, else use c.
  return mode === "open" ? 1 : 0;
}

// Make ONE island match a mode. Nothing else is allowed to change how an island looks.
function applyMode(island: Island, mode: Mode): void {
  // Write the mode into the box's "data-mode" attribute. For the curve island, style.css reads it and glides to the right size.
  island.el.dataset.mode = mode;
  // For the spring island, point the spring at the new target and it moves the size by itself, frame by frame.
  if (island.spring) island.spring.setTarget(progressOf(mode));
}

// Change the remembered mode AND update every island, always together, so the memory and the screen can never disagree.
function setMode(mode: Mode): void {
  // First update the memory.
  state.mode = mode;
  // Then update every island from the memory.
  for (const island of islands) applyMode(island, state.mode);
}

// Flip all the islands: if they are closed make them open, otherwise make them closed.
function toggle(): void {
  // Choose the opposite mode and set it.
  setMode(state.mode === "closed" ? "open" : "closed");
}

// Read which way an island moves from its data-motion attribute in index.html, and stop with a clear message if it is something else.
function readMotion(el: HTMLElement): Motion {
  // The attribute's text (or undefined if the attribute is missing).
  const value = el.dataset.motion;
  // Only "curve" and "spring" are allowed.
  if (value !== "curve" && value !== "spring") throw new Error(`data-motion must be "curve" or "spring", found: ${value}`);
  // Now TypeScript knows the value is one of the two.
  return value;
}

// Get the islands ready. main.ts calls this once, with every island box on the page.
export function initNotch(els: HTMLElement[]): void {
  // Do the same setup for each box in the list.
  for (const el of els) {
    // Find out how this island moves.
    const motion = readMotion(el);
    // Build the island record. Only the spring kind gets a spring: every new number it makes is painted onto this island, starting at the current mode.
    const island: Island = {
      el,
      motion,
      spring: motion === "spring" ? createSpring(SPRING, (p) => paint(el, p), progressOf(state.mode)) : null,
    };
    // Add it to the list, so setMode can reach it.
    islands.push(island);
    // Show the starting mode (closed) on the screen right away.
    applyMode(island, state.mode);
    // A click on ANY island flips ALL of them, so both start moving at the same moment and we can compare them.
    el.addEventListener("click", toggle);
  }
}
