// Bring in the state (the remembered mode) and the Mode type from state.ts.
import { state, type Mode } from "./state";

// The ONE function that makes the screen match a mode. Nothing else is allowed to change how the island looks.
function applyMode(el: HTMLElement, mode: Mode): void {
  // Write the mode into the box's "data-mode" attribute (it shows up in the HTML as data-mode="open"). The CSS in style.css reads that attribute and picks the size.
  el.dataset.mode = mode;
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
  // "a ? b : c" means: if a is true use b, else use c.
  setMode(el, state.mode === "closed" ? "open" : "closed");
}

// Get the island ready. main.ts calls this once, with the pill's box.
export function initNotch(el: HTMLElement): void {
  // Show the starting mode (closed) on the screen right away.
  applyMode(el, state.mode);
  // Every click on the island flips it between closed and open.
  el.addEventListener("click", () => toggle(el));
}