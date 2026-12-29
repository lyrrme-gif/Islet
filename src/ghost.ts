// ghost.ts: the LOOK of ghost mode (Settings > Island > "Tap Ctrl to see through"). src-tauri/src/ghost.rs decides WHEN (and lets the clicks through); this file only fades the island into a faint ghost and back.
// It uses the browser's animate(), which lies ON TOP of every CSS rule while it runs, so no theme or state rule has to know about ghosts, and cancelling it puts everything back exactly as it was.

// invoke = call a Rust command; listen = hear a message from Rust.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// The settings: read now and hear about changes.
import { getSetting, onSettingChange } from "./settingsStore";

// How long turning into a ghost (and back) takes, in milliseconds.
const TIME = 260;
// The animations that are holding the ghost look right now. Empty = the island is solid.
let running: Animation[] = [];

// Animate one element (if it is there) and keep the last picture until we take it back.
function play(selector: string, frames: Keyframe[]): void {
  // Find it.
  const element = document.querySelector(selector);
  // Not on this page (for example no glass theme): skip.
  if (!element) return;
  // "forwards" = stay on the last frame.
  running.push(element.animate(frames, { duration: TIME, easing: "cubic-bezier(0.22, 1, 0.36, 1)", fill: "forwards" }));
}

// Turn the ghost look on.
function show(): void {
  // Drop an older round first (a quick second tap).
  running.forEach((animation) => animation.cancel());
  running = [];
  // What is written on the island: almost gone and slightly soft, so what is behind reads clearly.
  play("#notch", [{ filter: "opacity(0.1) blur(1.5px)" }]);
  // The dock, the side pills, the game bar and the glass picture fade with it. A filter multiplies, so a part that is hidden stays hidden.
  for (const part of ["#dock", "#side-layer", "#gamemode-light", "#glass"]) play(part, [{ filter: "opacity(0.14)" }]);
  // The shape: the black drains away to a thin smoke, a light rim with a dark halo stays (seen on white AND on black), and the rim flashes once on the way.
  const halo = "drop-shadow(0 0 1px rgb(0 0 0 / 0.75)) drop-shadow(0 6px 14px rgb(0 0 0 / 0.22))";
  play("#notch-shape path", [
    { offset: 0.45, fill: "rgb(0 0 0 / 0.14)", stroke: "rgb(255 255 255 / 0.95)", strokeWidth: "1.8px", filter: `drop-shadow(0 0 7px rgb(255 255 255 / 0.55)) ${halo}` },
    { offset: 1, fill: "rgb(0 0 0 / 0.08)", stroke: "rgb(255 255 255 / 0.42)", strokeWidth: "1.1px", filter: halo },
  ]);
}

// Back to solid: play the same animations backwards, then remove them.
function hide(): void {
  // Take the list, so a new round starts clean.
  const old = running;
  running = [];
  for (const animation of old) {
    // Remove it once it is back at the start.
    animation.onfinish = () => animation.cancel();
    animation.reverse();
  }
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
