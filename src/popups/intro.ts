// intro.ts: the STARTUP ANIMATION. The island grows, "islet" is written by hand, a little water line runs under it, then the island closes.
import { registerActivity, showActivity } from "../activities"; // puts our box inside the island
import { getSetting } from "../settingsStore"; // reads the On / Off switch

// The box, built once. Each path is one pen stroke; pathLength="1" lets the CSS draw any stroke from 0 to 1.
const box = document.createElement("div"); // the box the island shows
box.id = "intro-popup"; // its name for the CSS
box.innerHTML = `<svg viewBox="0 0 132 62" aria-label="islet">
<defs><linearGradient id="intro-ink" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="132" y2="0"><stop offset="0" stop-color="#8fd8ff"/><stop offset=".5" stop-color="#fff"/><stop offset="1" stop-color="#b9b6ff"/></linearGradient></defs>
<path class="word" pathLength="1" d="M6 42C12 38 18 30 22 22C21 30 17 40 21 43C26 46 32 36 40 24C40 30 50 34 47 40C45 45 37 45 34 42C40 46 52 43 58 36C66 28 74 14 70 9C66 5 62 16 62 30C61 42 65 46 71 43C76 40 86 34 86 28C86 22 78 24 76 32C74 42 80 47 88 43C94 39 101 24 106 8C103 20 98 38 102 43C106 47 113 42 118 36"/>
<path class="cross" pathLength="1" d="M94 22L114 21"/>
<path class="dot" pathLength="1" d="M24 13L24.1 13"/>
<path class="wave" pathLength="1" d="M24 55Q35 50 46 55T68 55T90 55T112 55"/>
</svg>`; // the word (pen path), the t bar, the i dot, the water line

// Priority 100: nothing covers the intro. ms 3600: how long the island stays grown.
registerActivity({ id: "intro", priority: 100, waits: false, ms: 3600, element: box, size: () => ({ width: 230, height: 76 }) });

// Play it now (also the console test: notch.intro()). Taking the class off and on again restarts the drawing.
export function playIntro(): void {
  box.classList.remove("play"); // stop an old run
  void box.offsetWidth; // make the page notice before adding it again
  box.classList.add("play"); // start drawing
  showActivity("intro", 3600); // grow the island
}

// main.ts calls this once at start. The short wait lets the island appear first.
export function initIntro(): void {
  if (getSetting("introAnimation") === "off" || location.search.includes("preview")) return; // switched off in Settings
  window.setTimeout(playIntro, 700); // after the page settled
}
