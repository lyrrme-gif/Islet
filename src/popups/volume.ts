// volume.ts: the VOLUME POP-UP. When the speaker volume or the mute switch changes, the island grows a little and shows a smooth rounded speaker, a row of thin rounded bars that rise from short to tall and fade in as the volume goes up (like a sound meter), and a number that rolls to the new value. No glow, no bouncing, only smooth fades. It has its own box and tells the activity manager (activities.ts) about itself; it never touches any other pop-up.

// Bring in listen: it lets this page hear the messages the Rust side sends (here "volume-changed" from volume.rs).
import { listen } from "@tauri-apps/api/event";
// Bring in the activity manager: registerActivity tells it this pop-up exists, showActivity asks it to show the pop-up.
import { registerActivity, showActivity } from "../activities";
// Bring in getSetting: the pop-up reads its settings (on / off, how long) each time it is needed, so a change in the settings window works at once.
import { getSetting } from "../settingsStore";

// The size of the island while the volume pop-up shows, in pixels. Wide enough for the icon, the bars and the number.
const POPUP_SIZE = { width: 272, height: 46 };

// An event older than this (in milliseconds) is thrown away: it would show an out-of-date volume (for example after the PC woke from sleep).
const STALE_MS = 8000;

// How many bars the meter has.
const BAR_COUNT = 22;

// The box of this pop-up. It is built here once and put into the island by the manager.
const box = document.createElement("div");
// Give it an id, so style.css can style it.
box.id = "volume-popup";
// Its content, on a 24 x 24 grid: the speaker body, three sound waves (small, medium, big) and a cross for mute. Then the meter (the bars are added below) and the number. pathLength="1" on the cross makes its length 1 unit, so style.css can "draw" it with a dash animation.
box.innerHTML = `
  <svg id="volume-icon" viewBox="0 0 24 24" aria-hidden="true">
    <path class="speaker" d="M3.4 9.6h2.9l5.1-4.1v13l-5.1-4.1H3.4z" />
    <path class="wave wave-1" d="M14.6 9.9a3 3 0 0 1 0 4.2" />
    <path class="wave wave-2" d="M17 7.6a6.2 6.2 0 0 1 0 8.8" />
    <path class="wave wave-3" d="M19.4 5.4a9.4 9.4 0 0 1 0 13.2" />
    <path class="cross" pathLength="1" d="M14.8 9.6l5.4 4.8M20.2 9.6l-5.4 4.8" />
  </svg>
  <div class="meter" id="volume-meter"></div>
  <span id="volume-number"></span>
`;

// The speaker icon: we tell style.css how many waves to light.
const icon = box.querySelector<SVGElement>("#volume-icon")!;
// The row that holds the bars.
const meter = box.querySelector<HTMLElement>("#volume-meter")!;
// The number next to the bars.
const number = box.querySelector<HTMLElement>("#volume-number")!;

// Build the bars once. Each is a small rounded stick. Their heights rise from short (left) to tall (right), like the bars of a signal icon.
const bars: HTMLElement[] = [];
// One bar per step.
for (let index = 0; index < BAR_COUNT; index++) {
  // A new empty bar.
  const bar = document.createElement("i");
  // Its height in pixels: 8 for the first bar up to 24 for the last, in a smooth line.
  bar.style.height = `${8 + (index / (BAR_COUNT - 1)) * 16}px`;
  // Put it into the row.
  meter.appendChild(bar);
  // Remember it, so showVolume can light it later.
  bars.push(bar);
}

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

// Tell the manager about this pop-up. priority 10: the user just did this with their hands, so it should show at once. waits: false = if something stronger takes the island, the volume bar is dropped (it would be out of date later). ms: the default time on screen; showVolume replaces it with the setting every time.
registerActivity({ id: "volume", priority: 10, waits: false, ms: 1500, element: box, size: () => POPUP_SIZE });

// Show the pop-up for a volume level (0 to 1). "at" is when the change happened (milliseconds since 1970); it defaults to now, which is what the console test uses.
export function showVolume(level: number, muted: boolean, at: number = Date.now()): void {
  // The setting "off" means: never show this pop-up.
  if (getSetting("volumeEnabled") === "off") return;
  // Drop events that are too old.
  if (Date.now() - at > STALE_MS) return;
  // The level kept between 0 and 1.
  const clean = Math.min(1, Math.max(0, level));
  // A muted speaker shows empty bars (Windows keeps the real volume).
  const shown = muted ? 0 : clean;
  // Was the pop-up already on screen? If not, the number should appear at once instead of rolling up from the old value.
  const alreadyOn = box.classList.contains("on");
  // Light every bar: bar number i is fully lit when the level has passed it, partly lit while the level is inside it, and dim when the level is below it. So the meter fills smoothly, even between two bars.
  bars.forEach((bar, index) => bar.style.setProperty("--lit", String(Math.min(1, Math.max(0, shown * BAR_COUNT - index)))));
  // Tell style.css whether the speaker is muted (it turns the cross red and dims the speaker).
  box.dataset.muted = String(muted || clean === 0);
  // How many waves to light: none when silent, 1 up to a third, 2 up to two thirds, 3 above.
  icon.dataset.waves = shown === 0 ? "0" : shown < 0.34 ? "1" : shown < 0.67 ? "2" : "3";
  // Stop a roll that is still running (a new one starts below if needed).
  cancelAnimationFrame(rollFrame);
  // No roll is waiting any more.
  rollFrame = 0;
  // Muted: the word "mute" replaces the number. The next number starts without rolling.
  if (muted || clean === 0) {
    // Write the word.
    number.textContent = muted ? "mute" : "0";
    // Remember 0 as the number on screen, so the next volume starts fresh.
    shownNumber = 0;
    // And as the target.
    targetNumber = 0;
  } else {
    // The number we want on screen, as a whole percent.
    targetNumber = Math.round(clean * 100);
    // First time on screen, or coming from mute / zero: jump straight to it. Otherwise roll from the old number.
    if (!alreadyOn || shownNumber === 0) shownNumber = targetNumber;
    // Start rolling (a roll that lands at once just writes the number).
    roll();
  }
  // How long it stays on screen: the setting is in seconds, the manager wants milliseconds.
  showActivity("volume", Number(getSetting("volumeSeconds")) * 1000);
}

// Start listening to the Rust side. main.ts calls this once.
export function initVolume(): void {
  // Rust sends "volume-changed" with level, muted and at. The ".catch" keeps a plain browser tab (no Tauri) from showing an error: there is simply no speaker there.
  listen<{ level: number; muted: boolean; at: number }>("volume-changed", (event) => showVolume(event.payload.level, event.payload.muted, event.payload.at)).catch(() => {});
}
