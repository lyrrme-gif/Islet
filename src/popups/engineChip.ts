// engineChip.ts: THE ENGINE OUTPUT CHIP (task 139, step P1). Whenever the voice engine DOES something with the island ("Timer set", "Added to your list" ...), the island grows a little and shows a small icon and a short word, like the Copied chip. It has its own box and tells the activity manager (activities.ts) about itself. Every page tool (engineActions.ts) uses showEngineChip to give its answer a face.

// Bring in the activity manager: registerActivity tells it this chip exists, showActivity asks it to show the chip.
import { registerActivity, showActivity } from "../activities";
// Bring in getSetting: the chip reads its settings each time it is needed, so a change in the settings window works at once.
import { getSetting } from "../settingsStore";

// The small line drawings (on a 24 x 24 grid) the chip can show. A tool picks one by name. New icons are added here only.
const ICONS: Record<string, string> = {
  // A check mark: "done".
  check: "M5 12.5l4.5 4.5L19 7.5",
  // A clock: a circle with the two hands (timer, alarm).
  timer: "M12 7v5l3 2M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 0 0 0-17z",
  // A list: three lines with a dot in front of each (to-do, lists).
  list: "M9 6.5h10M9 12h10M9 17.5h10M5 6.5h.01M5 12h.01M5 17.5h.01",
  // A bell (reminder).
  bell: "M6 16.5v-5a6 6 0 0 1 12 0v5l1.5 1.5h-15zM10 20.5h4",
  // A calendar page (calendar events).
  calendar: "M5 6.5h14v13H5zM5 10.5h14M9 4v4M15 4v4",
  // A small "i" in a circle (plain information).
  info: "M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 0 0 0-17zM12 11v5M12 8h.01",
  // A cross: "that did not work".
  cross: "M6.5 6.5l11 11M17.5 6.5l-11 11",
  // A ring with a dot in the middle (recording).
  record: "M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 0 0 0-17zM12 12h.01",
  // A picture frame with a mountain and a sun (wallpaper).
  image: "M5 5.5h14v13H5zM5 15.5l4-4 3 3 2-2 5 5M15.5 9.5h.01",
  // A speaker with sound waves (the volume of one app).
  volume: "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11",
  // A speaker with a cross (an app that is muted).
  mute: "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM16 9.5l5 5M21 9.5l-5 5",
};

// The colour of each kind of chip. "good" is the green of the Copied chip, "bad" a soft red, "info" a calm blue.
const TONES: Record<string, string> = { good: "#30d158", bad: "#ff453a", info: "#64d2ff" };

// What a tool hands the chip: the words, an optional icon name and an optional tone.
export type EngineChip = { text: string; icon?: string; tone?: "good" | "bad" | "info" };

// The height of the chip, in pixels (the same as the Copied chip).
const CHIP_HEIGHT = 36;
// The room around the words: left / right padding (14 + 14), the icon (18) and the gap between (8).
const CHIP_EXTRA = 14 + 14 + 18 + 8;
// The widest the chip may get, in pixels (longer words are cut with "...").
const CHIP_MAX = 360;

// The box of this chip. It is built here once and put into the island by the manager.
const box = document.createElement("div");
// Give it an id, so engineChip.css can style it.
box.id = "engine-chip";
// Its content: the icon (an empty drawing, filled by each chip) and the words.
box.innerHTML = `
  <svg id="engine-chip-icon" viewBox="0 0 24 24" aria-hidden="true">
    <path d="" />
  </svg>
  <span id="engine-chip-name"></span>
`;

// The icon's line and the words.
const pathEl = box.querySelector<SVGPathElement>("#engine-chip-icon path")!;
const nameEl = box.querySelector<HTMLElement>("#engine-chip-name")!;

// A canvas that only measures how wide a text is (never shown).
const ruler = document.createElement("canvas").getContext("2d");

// How wide the words are, in pixels, in the chip's font.
function textWidth(text: string): number {
  // Without a ruler (very unlikely) guess 9 pixels per letter.
  if (!ruler) return text.length * 9;
  // The same font as engineChip.css gives the words.
  ruler.font = '600 15px system-ui, "Segoe UI", sans-serif';
  return Math.ceil(ruler.measureText(text).width);
}

// Tell the manager about this chip. priority 8: a bit stronger than "Copied" (it is the answer to something the user just SAID), but weaker than the system pop-ups (volume, power, music). waits: false = if something stronger owns the island, this news is dropped (the subtitle still shows it). ms: the default time on screen; showEngineChip replaces it with the setting every time.
registerActivity({ id: "engine-chip", priority: 8, waits: false, ms: 2000, element: box, size: () => ({ width: Math.min(CHIP_MAX, textWidth(nameEl.textContent ?? "") + CHIP_EXTRA), height: CHIP_HEIGHT }) });

// Show the chip. Called by engineActions.ts after a page tool did its work.
export function showEngineChip(chip: EngineChip): void {
  // The setting "off" means: never show this chip.
  if (getSetting("engineChipMode") === "off") return;
  // The words.
  nameEl.textContent = chip.text;
  // The icon: the one asked for, or a check mark.
  pathEl.setAttribute("d", ICONS[chip.icon ?? "check"] ?? ICONS.check);
  // The colour: the tone asked for, or green.
  box.style.color = TONES[chip.tone ?? "good"] ?? TONES.good;
  // How long it stays on screen: the setting is in seconds, the manager wants milliseconds.
  showActivity("engine-chip", Number(getSetting("engineChipSeconds")) * 1000);
}
