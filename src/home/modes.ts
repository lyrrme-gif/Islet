// modes.ts: every widget has a DARK and a LIGHT mode, chosen with a button on its tile in edit mode.
const KEY = "islet.widgetModes"; // where the choices are kept
const LIGHT_BY_NATURE = ["wind", "hours", "flipclock", "dialclock"]; // these are drawn light to begin with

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

// The sun / moon button for edit mode.
export function modeButton(id: string, box: HTMLElement): HTMLElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "home-mode";
  const label = (): void => { // the picture shows the mode a press gives
    button.textContent = modeOf(id) === "dark" ? "\u2600" : "\u263e";
    button.setAttribute("aria-label", modeOf(id) === "dark" ? "Light mode" : "Dark mode");
  };
  button.addEventListener("pointerdown", (e) => e.stopPropagation()); // the press must not start a drag
  button.addEventListener("click", (e) => {
    e.stopPropagation(); // the island does not take this click too
    const all = saved();
    all[id] = modeOf(id) === "dark" ? "light" : "dark"; // switch
    try { localStorage.setItem(KEY, JSON.stringify(all)); } catch { /* storage full: the choice is lost, nothing breaks */ }
    paintMode(id, box); // show it at once
    label();
  });
  label();
  return button;
}