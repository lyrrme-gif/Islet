// Bring in the state (the remembered mode and motion) and their types from state.ts.
import { state, type Mode, type Motion } from "./state";
// Bring in the spring builder and its type from spring.ts.
import { createSpring, type Spring } from "./spring";

// How the spring feels. Stiffness 300 + damping 26 = fast, with a small bounce past the target (about 3 percent) before it settles. Change these two numbers to tune it.
const SPRING = { stiffness: 300, damping: 26 };

// The spring that moves our progress number (0 = closed, 1 = open). It is created in initNotch.
let spring: Spring | null = null;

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

// Draw the island at a given progress p (0 = fully closed, 1 = fully open) by writing its size straight onto the box.
function paint(el: HTMLElement, p: number): void {
  // Width: between the closed width and the open width (both read from style.css).
  el.style.width = `${lerp(cssPx("--notch-w"), cssPx("--notch-open-w"), p)}px`;
  // Height: between the closed height and the open height.
  el.style.height = `${lerp(cssPx("--notch-h"), cssPx("--notch-open-h"), p)}px`;
  // Corner roundness: between the closed corner and the open corner.
  el.style.borderRadius = `${lerp(cssPx("--notch-r"), cssPx("--notch-open-r"), p)}px`;
}

// Remove the sizes that paint wrote, so the CSS rules (and the CSS curve) are in charge again.
function clearPaint(el: HTMLElement): void {
  // An empty text removes the inline value.
  el.style.width = "";
  // Same for the height.
  el.style.height = "";
  // Same for the corners.
  el.style.borderRadius = "";
}

// Turn a mode into a progress number: open = 1, closed = 0.
function progressOf(mode: Mode): number {
  // "a ? b : c" means: if a is true use b, else use c.
  return mode === "open" ? 1 : 0;
}

// The ONE function that makes the screen match a mode. Nothing else is allowed to change how the island looks.
function applyMode(el: HTMLElement, mode: Mode): void {
  // Write the mode into the box's "data-mode" attribute. With the CSS engine, style.css reads it and glides to the right size.
  el.dataset.mode = mode;
  // With the spring engine, point the spring at the new target and it moves the size by itself, frame by frame.
  if (state.motion === "spring" && spring) spring.setTarget(progressOf(mode));
}

// Switch between the two engines (curve / spring) without any visible jump.
function applyMotion(el: HTMLElement, motion: Motion): void {
  // Write the engine into "data-motion". style.css switches its transition off when it says "spring".
  el.dataset.motion = motion;
  // Put the spring exactly where the island is now, and stop it. (This also paints once.)
  spring?.jumpTo(progressOf(state.mode));
  // Going back to the curve: remove the written sizes so the CSS rules take over. They give the same size, so nothing jumps.
  if (motion === "curve") clearPaint(el);
}

// Change the remembered mode AND update the screen, always together, so the two can never disagree.
function setMode(el: HTMLElement, mode: Mode): void {
  // First update the memory.
  state.mode = mode;
  // Then update the screen from the memory.
  applyMode(el, state.mode);
}

// Flip the island: if it is closed make it open, otherwise make it closed.
function toggle(el: HTMLElement): void {
  // Choose the opposite mode and set it.
  setMode(el, state.mode === "closed" ? "open" : "closed");
}

// Flip the engine: curve -> spring, spring -> curve.
function toggleMotion(el: HTMLElement): void {
  // First update the memory.
  state.motion = state.motion === "curve" ? "spring" : "curve";
  // Then update the screen from the memory.
  applyMotion(el, state.motion);
  // Say in the browser console (F12) which engine is on, so we always know what we are looking at.
  console.log("motion:", state.motion);
}

// Get the island ready. main.ts calls this once, with the pill's box.
export function initNotch(el: HTMLElement): void {
  // Build the spring: every new number it makes is painted onto the island. It starts at the progress of the current mode.
  spring = createSpring(SPRING, (p) => paint(el, p), progressOf(state.mode));
  // Show the starting engine on the screen right away.
  el.dataset.motion = state.motion;
  // Show the starting mode (closed) on the screen right away.
  applyMode(el, state.mode);
  // Every click on the island flips it between closed and open.
  el.addEventListener("click", () => toggle(el));
  // Pressing the M key anywhere on the page switches between the curve and the spring.
  document.addEventListener("keydown", (e) => {
    // Only react to the letter m (small or capital).
    if (e.key.toLowerCase() === "m") toggleMotion(el);
  });
}
