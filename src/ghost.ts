// ghost.ts: the LOOK of ghost mode (Settings > Island > "Tap Ctrl to see through"). src-tauri/src/ghost.rs decides WHEN (and lets the clicks through); this file only swaps the island for a faint ghost and back, in one single step.
// It uses the browser's animate(), which lies ON TOP of every CSS rule while it runs, so no theme or state rule has to know about ghosts, and cancelling it puts everything back exactly as it was.

// invoke = call a Rust command; listen = hear a message from Rust.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// The settings: read now and hear about changes.
import { getSetting, onSettingChange } from "./settingsStore";

// The styles that are holding the ghost look right now. Empty = the island is solid.
let running: Animation[] = [];

// Lay one ghost style over an element (if it is there). Duration 0 = it is there at the very next picture, no steps in between.
function play(selector: string, style: Keyframe): void {
  // Find it.
  const element = document.querySelector(selector);
  // Not on this page (for example no glass theme): skip.
  if (!element) return;
  // "forwards" = it stays until we cancel it.
  running.push(element.animate([style, style], { duration: 0, fill: "forwards" }));
}

// Back to solid, also in one step: remove every ghost style.
function hide(): void {
  running.forEach((animation) => animation.cancel());
  running = [];
}

// Turn the ghost look on.
function show(): void {
  // Never two layers on top of each other.
  hide();
  // What is written on the island: almost gone and slightly soft, so what is behind reads clearly.
  play("#notch", { filter: "opacity(0.1) blur(1.5px)" });
  // The dock, the side pills, the game bar and the glass picture fade with it. A filter multiplies, so a part that is hidden stays hidden.
  for (const part of ["#dock", "#side-layer", "#gamemode-light", "#glass"]) play(part, { filter: "opacity(0.14)" });
  // The black water edge is a solid black drawing of its own: it must go completely, or it stays as a dark bulge.
  play("#black-swell", { opacity: 0 });
  // The shape: only a thin smoke, a light rim and a dark halo are left (seen on white AND on black).
  play("#notch-shape path", { fill: "rgb(0 0 0 / 0.08)", stroke: "rgb(255 255 255 / 0.42)", strokeWidth: "1.1px", filter: "drop-shadow(0 0 1px rgb(0 0 0 / 0.75)) drop-shadow(0 6px 14px rgb(0 0 0 / 0.22))" });
}

// Start everything. main.ts calls this once.
export function initGhost(): void {
  // Outside the desktop window there is no Rust to talk to.
  if (!("__TAURI_INTERNALS__" in window)) return;
  // Tell Rust whether the setting is on.
  const tell = (): void => {
    invoke("ghost_set_enabled", { on: getSetting("islandGhost") !== "off" }).catch(() => {});
  };
  // Now, and whenever it changes.
  tell();
  onSettingChange((id) => {
    if (id === "islandGhost") tell();
  });
  // Rust says when the island becomes a ghost or solid again.
  listen<boolean>("ghost", (event) => (event.payload ? show() : hide())).catch(() => {});
}
