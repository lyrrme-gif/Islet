// modes.ts: every Home widget has three looks: GLASS (the normal one), DARK and LIGHT. A round button on the tile (edit mode) walks through them.
const KEY = "islet.widgetLooks"; // where the choices are kept
const LOOKS = ["glass", "dark", "light"] as const; // the order of the button
export type Look = (typeof LOOKS)[number]; // one of the three words

let draft: Record<string, Look> | null = null; // choices made in edit mode, not saved yet

// The saved choices: widget id -> look.
function saved(): Record<string, Look> {
  try { return JSON.parse(localStorage.getItem(KEY) ?? "{}"); } catch { return {}; } // broken or blocked: no choices
}
const looksOf = (id: string): readonly Look[] => (["weather", "prayer"].includes(id) ? ["dark", "light"] : LOOKS); // weather and prayer have no glass
// The chosen look. A missing or not allowed choice gives the widget's normal one (weather and prayer: light).
export function lookOf(id: string): Look {
  const look = (draft ?? saved())[id]; // what was chosen
  if (look && looksOf(id).includes(look)) return look; // allowed: use it
  return ["weather", "prayer"].includes(id) ? "light" : "glass"; // else the normal look
}

// The button: go to the next look (only remembered for now).
export function nextLook(id: string): void {
  const looks = looksOf(id); // the looks this widget has
  const next = looks[(looks.indexOf(lookOf(id)) + 1) % looks.length]; // after the last comes the first
  draft = { ...(draft ?? saved()), [id]: next };
}

// Edit mode ends: keep = true saves the choices (Done), keep = false forgets them (Escape).
export function endLooks(keep: boolean): void {
  if (keep && draft) {
    try { localStorage.setItem(KEY, JSON.stringify(draft)); } catch { /* blocked: the choice is lost at the next start */ }
  }
  draft = null;
}

// Photo, Cat and Dog have no look and no card: they are always just themselves.
export const isPlain = (id: string): boolean => ["photo", "pet", "dog"].includes(id);

// Show the chosen look on the widget's box and on its tile (modes.css and musicwidget.css draw it).
export function paintMode(id: string, box: HTMLElement): void {
  if (isPlain(id)) return; // no look to show
  const look = lookOf(id);
  box.dataset.look = look;
  const tile = box.closest<HTMLElement>(".home-tile");
  if (tile) tile.dataset.look = look;
}
