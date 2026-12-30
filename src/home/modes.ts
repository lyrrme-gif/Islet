// modes.ts: every Home widget has three looks: GLASS (the normal one), DARK and LIGHT. A round button on the tile (edit mode) walks through them.
const KEY = "islet.widgetLooks"; // where the choices are kept
const LOOKS = ["glass", "dark", "light"] as const; // the order of the button
export type Look = (typeof LOOKS)[number]; // one of the three words
const LIGHT_BY_NATURE = ["flipclock"]; // these are drawn light to begin with
const OWN_COLOURS = ["music"]; // these colour themselves for each look (flipping a cover picture would look wrong)

let draft: Record<string, Look> | null = null; // choices made in edit mode, not saved yet

// The saved choices: widget id -> look.
function saved(): Record<string, Look> {
  try { return JSON.parse(localStorage.getItem(KEY) ?? "{}"); } catch { return {}; } // broken or blocked: no choices
}
export const lookOf = (id: string): Look => (draft ?? saved())[id] ?? "glass"; // the chosen look

// The button: go to the next look (only remembered for now).
export function nextLook(id: string): void {
  const next = LOOKS[(LOOKS.indexOf(lookOf(id)) + 1) % LOOKS.length]; // after the last comes the first
  draft = { ...(draft ?? saved()), [id]: next };
}

// Edit mode ends: keep = true saves the choices (Done), keep = false forgets them (Escape).
export function endLooks(keep: boolean): void {
  if (keep && draft) {
    try { localStorage.setItem(KEY, JSON.stringify(draft)); } catch { /* blocked: the choice is lost at the next start */ }
  }
  draft = null;
}

// Show the chosen look on the widget's box and on its tile (modes.css and musicwidget.css draw it).
export function paintMode(id: string, box: HTMLElement): void {
  const look = lookOf(id);
  box.dataset.look = look;
  const tile = box.closest<HTMLElement>(".home-tile");
  if (tile) tile.dataset.look = look;
  // Flip the colours when the wanted look is the opposite of how the widget is drawn.
  const flip = LIGHT_BY_NATURE.includes(id) ? look === "dark" : look === "light";
  box.classList.toggle("mode-flip", flip && !OWN_COLOURS.includes(id));
}
