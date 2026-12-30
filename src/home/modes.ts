// modes.ts: every widget has a DARK and a LIGHT mode, read from what was saved (the switch button was removed).
const KEY = "islet.widgetModes"; // where the choices are kept
const LIGHT_BY_NATURE = ["flipclock"]; // these are drawn light to begin with

// The saved choices: widget id -> "dark" or "light".
function saved(): Record<string, string> {
  try { return JSON.parse(localStorage.getItem(KEY) ?? "{}"); } catch { return {}; } // broken or blocked: no choices
}
const native = (id: string): string => (LIGHT_BY_NATURE.includes(id) ? "light" : "dark"); // how the widget is drawn
const modeOf = (id: string): string => saved()[id] ?? native(id); // the chosen mode

// Show the chosen mode on the widget's box: when it is not how the widget is drawn, its colours are flipped (modes.css).
export function paintMode(id: string, box: HTMLElement): void {
  box.classList.toggle("mode-flip", modeOf(id) !== native(id));
}
