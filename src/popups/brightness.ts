// brightness.ts: the BRIGHTNESS POP-UP. When the screen brightness changes, the island grows a little and shows a sun whose rays get longer with the level, a glowing bar with a knob, and a number that rolls to the new value. It has its own box and tells the activity manager (activities.ts) about itself; it never touches any other pop-up.

// Bring in listen: it lets this page hear the messages the Rust side sends (here "brightness-changed" from brightness.rs).
import { listen } from "@tauri-apps/api/event";
// Bring in the activity manager: registerActivity tells it this pop-up exists, showActivity asks it to show the pop-up.
import { registerActivity, showActivity } from "../activities";
// Bring in getSetting: the pop-up reads its settings (on / off, how long) each time it is needed, so a change in the settings window works at once.
import { getSetting } from "../settingsStore";

// The size of the island while the brightness pop-up shows, in pixels. The same as the volume pop-up, so the island does not change size when you switch between the two.
const POPUP_SIZE = { width: 272, height: 46 };

// An event older than this (in milliseconds) is thrown away: it would show an out-of-date brightness (for example after the PC woke from sleep).
const STALE_MS = 8000;

// The box of this pop-up. It is built here once and put into the island by the manager.
const box = document.createElement("div");
// Give it an id, so style.css can style it.
box.id = "brightness-popup";
// Its content, on a 24 x 24 grid: a sun (a circle in the middle and 8 rays around it, grouped so style.css can grow and shrink them together), then the bar (a track with a glowing fill; the knob is drawn by style.css) and the number.
box.innerHTML = `
  <svg id="brightness-icon" viewBox="0 0 24 24" aria-hidden="true">
    <circle class="sun" cx="12" cy="12" r="4.2" />
    <g class="rays">
      <path d="M12 2.4v2.6M12 19v2.6M2.4 12H5M19 12h2.6M5.2 5.2l1.8 1.8M17 17l1.8 1.8M18.8 5.2L17 7M7 17l-1.8 1.8" />
    </g>
  </svg>
  <div id="brightness-track"><div id="brightness-fill"></div></div>
  <span id="brightness-number"></span>
`;

// The sun icon: we tell style.css how long the rays are.
const icon = box.querySelector<SVGElement>("#brightness-icon")!;
// The coloured part of the bar (its width shows the brightness).
const fill = box.querySelector<HTMLElement>("#brightness-fill")!;
// The number next to the bar.
const number = box.querySelector<HTMLElement>("#brightness-number")!;

// The number that is on screen right now (it moves towards the target a bit every frame, so it rolls instead of jumping).
let shownNumber = 0;
// The number it is rolling towards.
let targetNumber = 0;
// The browser's number for the waiting animation frame, so we never run two rolls at once. 0 = none is waiting.
let rollFrame = 0;

// Make the number take one step towards its target, and ask for the next frame until it arrives.
function roll(): void {
  // Move 35 percent of the remaining distance: fast at first, then it lands softly.
  shownNumber += (targetNumber - shownNumber) * 0.35;
  // Close enough (less than half a number away): land exactly on the target.
  if (Math.abs(targetNumber - shownNumber) < 0.5) shownNumber = targetNumber;
  // Write the rounded number on screen.
  number.textContent = String(Math.round(shownNumber));
  // Not there yet: come back next frame. There yet: forget the frame number.
  rollFrame = shownNumber === targetNumber ? 0 : requestAnimationFrame(roll);
}

// Pick the colour for a brightness level (0 to 1): a dim, deep amber when the screen is dark, glowing towards a bright warm white when it is full.
function colorFor(level: number): string {
  // The hue (the colour on the colour wheel): 38 is amber, 48 is a lighter yellow.
  const hue = 38 + level * 10;
  // The saturation (how strong the colour is): rich when dim, nearly white when bright.
  const saturation = 90 - level * 50;
  // The lightness: darker when the screen is dark, light when it is bright.
  const lightness = 58 + level * 32;
  // Give the colour as text for CSS.
  return `hsl(${hue} ${saturation}% ${lightness}%)`;
}

// Tell the manager about this pop-up. priority 10: the user just did this with their hands, so it should show at once (same as volume). waits: false = if something stronger takes the island, the brightness bar is dropped (it would be out of date later). ms: the default time on screen; showBrightness replaces it with the setting every time.
registerActivity({ id: "brightness", priority: 10, waits: false, ms: 1500, element: box, size: () => POPUP_SIZE });

// Show the pop-up for a brightness level (0 to 1). "at" is when the change happened (milliseconds since 1970); it defaults to now, which is what the console test uses.
export function showBrightness(level: number, at: number = Date.now()): void {
  // The setting "off" means: never show this pop-up.
  if (getSetting("brightnessEnabled") === "off") return;
  // Drop events that are too old.
  if (Date.now() - at > STALE_MS) return;
  // The level kept between 0 and 1.
  const clean = Math.min(1, Math.max(0, level));
  // Was the pop-up already on screen? If not, the number should appear at once instead of rolling up from the old value.
  const alreadyOn = box.classList.contains("on");
  // The width of the fill, as a percent of the track.
  fill.style.width = `${clean * 100}%`;
  // The colour of everything bright in the pop-up (icon, fill, knob, glow).
  box.style.setProperty("--bri-color", colorFor(clean));
  // How long the rays are: 0.6 (short) at the darkest level up to 1 (full length) at the brightest. style.css scales the rays by this.
  icon.style.setProperty("--rays", String(0.6 + clean * 0.4));
  // How strong the rays shine: faint when dark, fully lit when bright.
  icon.style.setProperty("--rays-glow", String(0.35 + clean * 0.65));
  // Stop a roll that is still running (a new one starts below).
  cancelAnimationFrame(rollFrame);
  // No roll is waiting any more.
  rollFrame = 0;
  // The number we want on screen, as a whole percent.
  targetNumber = Math.round(clean * 100);
  // First time on screen: jump straight to it. Otherwise roll from the old number.
  if (!alreadyOn) shownNumber = targetNumber;
  // Start rolling (a roll that lands at once just writes the number).
  roll();
  // How long it stays on screen: the setting is in seconds, the manager wants milliseconds.
  showActivity("brightness", Number(getSetting("brightnessSeconds")) * 1000);
}

// Start listening to the Rust side. main.ts calls this once.
export function initBrightness(): void {
  // Rust sends "brightness-changed" with level and at. The ".catch" keeps a plain browser tab (no Tauri) from showing an error: there is simply no screen to watch there.
  listen<{ level: number; at: number }>("brightness-changed", (event) => showBrightness(event.payload.level, event.payload.at)).catch(() => {});
}
