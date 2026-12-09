// volume.ts: the VOLUME POP-UP. When the speaker volume or the mute switch changes, the island grows a little and shows a speaker icon with a bar for a moment. It has its own box and tells the activity manager (activities.ts) about itself; it never touches any other pop-up.

// Bring in listen: it lets this page hear the messages the Rust side sends (here "volume-changed" from volume.rs).
import { listen } from "@tauri-apps/api/event";
// Bring in the activity manager: registerActivity tells it about this pop-up, showActivity shows it.
import { registerActivity, showActivity } from "../activities";
// Bring in getSetting: the pop-up reads its settings (on / off, how long) each time it is needed, so a change in the settings window works at once.
import { getSetting } from "../settingsStore";

// The size of the island while the volume pop-up shows, in pixels. Wide enough for the icon, the bar and the number; a little taller than the closed pill.
const POPUP_SIZE = { width: 250, height: 40 };

// An event older than this (in milliseconds) is thrown away: it would show an out-of-date volume (for example after the PC woke from sleep).
const STALE_MS = 8000;

// The box of the pop-up.
const box = document.createElement("div");
// Give it an id, so style.css can style it.
box.id = "volume-popup";
// Its content: the speaker icon (20 x 20 grid), the bar (a track with a fill inside) and the number. Every drawn part has a class, so style.css can show or hide the waves and the cross.
box.innerHTML = `
  <svg id="volume-icon" viewBox="0 0 20 20" aria-hidden="true">
    <path class="speaker" d="M3 8h3.5L11 4.5v11L6.5 12H3z" />
    <path class="wave wave-1" d="M13.5 7.5a3.5 3.5 0 0 1 0 5" />
    <path class="wave wave-2" d="M15.5 5.5a6.5 6.5 0 0 1 0 9" />
    <path class="cross" d="M13.5 7.5l5 5M18.5 7.5l-5 5" />
  </svg>
  <div id="volume-track"><div id="volume-fill"></div></div>
  <span id="volume-number"></span>
`;

// The speaker icon, so we can tell style.css which drawing to show.
const icon = box.querySelector<SVGElement>("#volume-icon")!;
// The coloured part of the bar (its width shows the volume).
const fill = box.querySelector<HTMLElement>("#volume-fill")!;
// The number next to the bar.
const number = box.querySelector<HTMLElement>("#volume-number")!;

// Tell the manager about this pop-up. priority 10: the user just did this with their hands, so it should show at once. waits: false = if something stronger takes the island, the volume bar is dropped (it would be out of date later). ms: the default time on screen; showVolume replaces it with the setting every time.
registerActivity({ id: "volume", priority: 10, waits: false, ms: 1500, element: box, size: () => POPUP_SIZE });

// Show the volume on the island. level = 0 to 1, muted = true when the speaker is muted. at = when it changed (ms since 1970); leave it out for "now".
export function showVolume(level: number, muted: boolean, at: number = Date.now()): void {
  // The setting "volumeEnabled" can switch the whole pop-up off.
  if (getSetting("volumeEnabled") === "off") return;
  // Drop events that are too old.
  if (Date.now() - at > STALE_MS) return;
  // A muted speaker shows an empty bar (Windows keeps the real volume).
  const shown = muted ? 0 : Math.min(1, Math.max(0, level));
  // The width of the fill, as a percent of the track.
  fill.style.width = `${shown * 100}%`;
  // The number: rounded percent, or "mute".
  number.textContent = muted ? "mute" : `${Math.round(shown * 100)}`;
  // Tell style.css which icon to draw: muted (cross), low (one wave) or high (two waves).
  icon.dataset.state = muted || shown === 0 ? "mute" : shown < 0.5 ? "low" : "high";
  // How long it stays on screen: the setting is in seconds, the manager wants milliseconds.
  showActivity("volume", Number(getSetting("volumeSeconds")) * 1000);
}

// Start listening to the Rust side. main.ts calls this once.
export function initVolume(): void {
  // Rust sends "volume-changed" with level, muted and at. The ".catch" keeps a plain browser tab (no Tauri) from showing an error: there is simply no speaker there.
  listen<{ level: number; muted: boolean; at: number }>("volume-changed", (event) => showVolume(event.payload.level, event.payload.muted, event.payload.at)).catch(() => {});
}
