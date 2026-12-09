// volume.ts: the VOLUME POP-UP. When the speaker volume or the mute switch changes, the island grows a little and shows a speaker whose sound waves light up with the level, a glowing bar with a knob, and a number that rolls to the new value. The colour warms from icy white to orange-red when it gets loud. It has its own box and tells the activity manager (activities.ts) about itself; it never touches any other pop-up.

// Bring in listen: it lets this page hear the messages the Rust side sends (here "volume-changed" from volume.rs).
import { listen } from "@tauri-apps/api/event";
// Bring in the activity manager: registerActivity tells it about this pop-up, showActivity shows it.
import { registerActivity, showActivity } from "../activities";
// Bring in getSetting: the pop-up reads its settings (on / off, how long) each time it is needed, so a change in the settings window works at once.
import { getSetting } from "../settingsStore";

// The size of the island while the volume pop-up shows, in pixels. Wide enough for the icon, the bar and the number.
const POPUP_SIZE = { width: 272, height: 46 };

// An event older than this (in milliseconds) is thrown away: it would show an out-of-date volume (for example after the PC woke from sleep).
const STALE_MS = 8000;

// The box of the pop-up.
const box = document.createElement("div");
// Give it an id, so style.css can style it.
box.id = "volume-popup";
// Its content, on a 24 x 24 grid: the speaker body, three sound waves (small, medium, big) and a cross for mute. Then the bar (a track with a glowing fill; the knob is drawn by style.css) and the number. pathLength="1" on the cross makes its length 1 unit, so style.css can "draw" it with a dash animation.
box.innerHTML = `
  <svg id="volume-icon" viewBox="0 0 24 24" aria-hidden="true">
    <path class="speaker" d="M4 9.6h3.4L12.8 5v14l-5.4-4.6H4z" />
    <path class="wave wave-1" d="M15.6 9.7a3.4 3.4 0 0 1 0 4.6" />
    <path class="wave wave-2" d="M17.9 7.5a6.5 6.5 0 0 1 0 9" />
    <path class="wave wave-3" d="M20.2 5.3a9.6 9.6 0 0 1 0 13.4" />
    <path class="cross" pathLength="1" d="M15.8 9.4l5.2 5.2M21 9.4l-5.2 5.2" />
  </svg>
  <div id="volume-track"><div id="volume-fill"></div></div>
  <span id="volume-number"></span>
`;

// The speaker icon: we tell style.css how many waves to light and when to bump it.
const icon = box.querySelector<SVGElement>("#volume-icon")!;
// The coloured part of the bar (its width shows the volume).
const fill = box.querySelector<HTMLElement>("#volume-fill")!;
// The number next to the bar.
const number = box.querySelector<HTMLElement>("#volume-number")!;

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

// Pick the colour for a volume level (0 to 1): icy white up to 70 percent, then it warms through yellow to orange-red at 100 percent, so a loud volume looks "hot".
function colorFor(level: number): string {
  // How far into the loud zone we are: 0 at 70 percent or less, 1 at 100 percent.
  const heat = Math.min(1, Math.max(0, (level - 0.7) / 0.3));
  // The hue (the colour on the colour wheel): 200 is an icy blue, 25 is orange. It slides from one to the other.
  const hue = 200 - heat * 175;
  // The saturation (how strong the colour is): soft at first, vivid when hot.
  const saturation = 25 + heat * 70;
  // The lightness: a little darker when hot, so the orange stays rich.
  const lightness = 90 - heat * 26;
  // Give the colour as text for CSS.
  return `hsl(${hue} ${saturation}% ${lightness}%)`;
}

// Tell the manager about this pop-up. priority 10: the user just did this with their hands, so it should show at once. waits: false = if something stronger takes the island, the volume bar is dropped (it would be out of date later). ms: the default time on screen; showVolume replaces it with the setting every time.
registerActivity({ id: "volume", priority: 10, waits: false, ms: 1500, element: box, size: () => POPUP_SIZE });

// Show the volume on the island. level = 0 to 1, muted = true when the speaker is muted. at = when it changed (ms since 1970); leave it out for "now".
export function showVolume(level: number, muted: boolean, at: number = Date.now()): void {
  // The setting "volumeEnabled" can switch the whole pop-up off.
  if (getSetting("volumeEnabled") === "off") return;
  // Drop events that are too old.
  if (Date.now() - at > STALE_MS) return;
  // The level kept between 0 and 1.
  const clean = Math.min(1, Math.max(0, level));
  // A muted speaker shows an empty bar (Windows keeps the real volume).
  const shown = muted ? 0 : clean;
  // Was the pop-up already on screen? If not, the number should appear at once instead of rolling up from the old value.
  const alreadyOn = box.classList.contains("on");
  // The width of the fill, as a percent of the track.
  fill.style.width = `${shown * 100}%`;
  // Tell style.css whether the speaker is muted (it turns the cross red and the bar grey).
  box.dataset.muted = String(muted || clean === 0);
  // The colour of everything bright in the pop-up (icon, fill, knob, glow).
  box.style.setProperty("--vol-color", colorFor(shown));
  // How many waves to light: none when silent, 1 up to a third, 2 up to two thirds, 3 above.
  icon.dataset.waves = shown === 0 ? "0" : shown < 0.34 ? "1" : shown < 0.67 ? "2" : "3";
  // Restart the little "bump" of the icon: take the class away, force the browser to notice, then put it back, so the animation plays again on every key press.
  icon.classList.remove("bump");
  // Reading the size makes the browser apply the removal NOW.
  void icon.getBoundingClientRect();
  // Play the bump.
  icon.classList.add("bump");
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
