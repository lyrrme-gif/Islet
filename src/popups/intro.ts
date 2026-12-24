// intro.ts: the STARTUP ANIMATION. The island grows, "islet" is written by hand in white, then the island closes.
import { registerActivity, showActivity } from "../activities"; // puts our box inside the island
import { getSetting } from "../settingsStore"; // reads the On / Off switch
import { INTRO_WORD } from "./introWord"; // the drawing of the word, shared with the settings window
// The box, built once.
const box = document.createElement("div"); // the box the island shows
box.id = "intro-popup"; // its name for the CSS
box.innerHTML = INTRO_WORD; // the hand-written word (introWord.ts)

// Priority 100: nothing covers the intro. ms 3600: how long the island stays grown.
registerActivity({ id: "intro", priority: 100, waits: false, ms: 3600, element: box, size: () => ({ width: 230, height: 76 }) });

// Play it now (also the console test: notch.intro()). Taking the class off and on again restarts the drawing.
export function playIntro(): void {
  box.classList.remove("play"); // stop an old run
  void box.offsetWidth; // make the page notice before adding it again
  box.classList.add("play"); // start drawing
  showActivity("intro", 3600); // grow the island
}

// Show the island again (index.html hides it while starting): "idle" keeps only the date, battery ... hidden, nothing = show all.
function reveal(stage?: "idle"): void {
  if (stage) document.documentElement.dataset.booting = stage; // part of it
  else delete document.documentElement.dataset.booting; // everything
}

// main.ts calls this once at start. The short wait lets the island take its place while still hidden.
export function initIntro(): void {
  if (getSetting("introAnimation") === "off" || location.search.includes("preview")) return reveal(); // switched off in Settings (or the preview): show the island at once
  window.setTimeout(() => {
    playIntro(); // the animation takes the island first
    reveal("idle"); // then the island is shown, growing
    window.setTimeout(reveal, 800); // the pill's own content is free again once the animation covers it
  }, 150); // after the page settled
}
