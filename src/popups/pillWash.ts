// pillWash.ts: the colour GLOW behind the closed music pill (task 123 step C). It is painted on a canvas cut to the island's REAL outline, including the water edge, so the colour swells with the pill toward the cursor.
// The drawing itself is the same engine as the Music tab's background (musicAura.ts): soft blobs or the Lyra glow. Settings > Music > "Music pill: colour glow" chooses (Off by default = plain black, the user likes it plain).
import { createAura, auraLook } from "../tabs/musicAura"; // the shared drawing (soft blobs / Lyra glow), cut to the island shape
import { soundLevel, createBeat } from "../soundLevel"; // the shared loudness and a beat detector
import { audioWatch } from "../audioWatch"; // asks Rust for the sound feed only while we need it
import { getSetting, onSettingChange } from "../settingsStore"; // reads a saved setting, and tells us when one changes
import type { Palette } from "../tabs/coverColour"; // the two cover colours

// "rgb(12, 34, 56)" (how music.ts stores the colour on the pill) -> [12, 34, 56]. Anything unreadable -> null.
function readRgb(text: string): Palette["a"] | null { // Palette["a"] = the three-number colour type used everywhere the cover colours
  const n = text.match(/[\d.]+/g); // every number in the text
  if (!n || n.length < 3) return null; // not a colour
  return [Number(n[0]), Number(n[1]), Number(n[2])]; // red, green, blue
}

export function initPillWash(box: HTMLElement): void {
  const canvas = document.createElement("canvas"); // the picture behind the pill
  canvas.className = "mu-wash"; // style.css places it over the island and hides it unless data-on is set
  document.getElementById("notch")!.prepend(canvas); // on the island itself, so it has the island's size also while it glides
  const draw = createAura(canvas, () => auraLook(getSetting("musicPillGlow")), { strength: 0.8, quiet: 0.8 }); // the drawing function; the look is read on every frame, so a change in Settings shows at once
  const nextBeat = createBeat(); // this pill's own beat detector
  let last = 0; // time of the previous frame
  let resting = true; // true = no next frame is asked for (the glow is Off, so there is nothing to draw)

  function frame(time: number): void {
    const dt = Math.min(50, Math.max(0, time - last)); // milliseconds since the last frame (capped)
    last = time; // remember
    const mode = auraLook(getSetting("musicPillGlow")); // aura / glow / off
    const island = document.getElementById("notch"); // the island
    const shown = mode !== "off" && !!island && box.classList.contains("on") && island.dataset.mode !== "open"; // the glow is wanted: the setting is on, the pill is showing and the island is closed
    if (canvas.hasAttribute("data-on") !== (mode !== "off")) canvas.toggleAttribute("data-on", mode !== "off"); // show the canvas only while the setting is on (off = display: none, no cost)
    audioWatch("pillGlow", shown); // the sound feed runs only while the glow is on screen (its own name, so it never switches off the pill's bars)
    if (mode === "off") { resting = true; return; } // nothing to draw: ask for no more frames until the setting changes
    requestAnimationFrame(frame); // the glow is on: call again on the next screen frame
    const a = readRgb(box.style.getPropertyValue("--mu-a")), b = readRgb(box.style.getPropertyValue("--mu-b")); // the cover colours (empty until the cover is measured)
    const palette: Palette | null = shown && a && b ? { a, b } : null; // no colours = the glow fades out and then costs nothing
    const beat = nextBeat(time, dt, true, !!palette); // the beat (only with colours)
    draw({ time, playing: true, level: soundLevel(), beat, palette }); // paint one frame
  }
  function wake(): void { // start the loop again
    if (!resting) return; // it is already running: never start a second one
    resting = false; // running now
    requestAnimationFrame(frame); // the first frame
  }
  onSettingChange((id) => { if (id === "musicPillGlow") wake(); }); // the glow setting changed (also from the settings window)
  wake(); // one first frame at start
}
