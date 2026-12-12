// edgedock.ts: the EDGE DOCKS. A tall black pill attached to the LEFT edge of the screen and another on the RIGHT edge. Each one hides off-screen and slides out when the mouse rests on the screen edge (in the height of the dock), or when you drag files toward that edge. LEFT dock = your Windows APPS (programs, folders, links: click = open it; drop a file, program or folder on it = it is added). RIGHT dock = ISLAND FUNCTIONS: Clipboard (click = open the Clipboard tab; DROP FILES on the dock = they are kept as clipboard cards), Shazam and Record.
// The pencil button at the bottom switches EDIT MODE: the dock gets wider and shows the names with a red minus. On the left dock it also shows a box where you type a program path, folder or link; on the right dock it shows the missing functions as chips you can add back.
// The lists are saved in the browser storage (keys "lyrrs-notch-edge-left" / "-right", so the backup file keeps them). Rust only needs to know where a SHOWN dock is, so clicks on it are not lost (command set_edge_rect); the cursor position comes from Rust's "cursor-pos" event.

// invoke = call a Rust command; listen = hear a Rust message (named listenEvent so it does not clash with Shazam's listen below).
import { invoke } from "@tauri-apps/api/core";
import { listen as listenEvent } from "@tauri-apps/api/event";
// The window's drag-and-drop hook (Tauri tells us where dragged files are, even over a transparent window).
import { getCurrentWebview } from "@tauri-apps/api/webview";
// The settings: read now, and hear about changes.
import { getSetting, onSettingChange } from "./settingsStore";
// The Edge docks settings turned into numbers (the preview in the settings window uses the same ones).
import { readLook, dockWidth, dockTop, EDIT_WIDTH } from "./edgeLook";
// Open the island, and choose a tab.
import { openIsland } from "./notch";
import { setTab, tabIcon } from "./tabs/tabs";
// The Shazam and Record actions and their icons are shared with the shortcut pills.
import { listen as startShazam, record, SHAZAM_ICON, RECORD_ICON } from "./shortcuts";

// The two sides.
type Side = "left" | "right";
const SIDES: Side[] = ["left", "right"];
// One button: a built-in one (clipboard, shazam, record) or an app / folder / link the user added.
// (Each kind is its own member of the union, so TypeScript knows that only an "app" has a target and a label.)
type Item = { kind: "clipboard" } | { kind: "shazam" } | { kind: "record" } | { kind: "app"; target: string; label: string };

// How far above and below the dock the cursor may be and still count as "at the dock" (pixels).
const BAND = 24;

// Built-in buttons: their names (tooltip and edit list) and the order they are offered in.
const BUILTIN: { kind: "clipboard" | "shazam" | "record"; label: string }[] = [
  { kind: "clipboard", label: "Clipboard" },
  { kind: "shazam", label: "Shazam" },
  { kind: "record", label: "Record" },
];
// A clipboard icon for when the Clipboard tab (which owns the usual icon) is switched off.
const CLIPBOARD_FALLBACK = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="4.5" y="4" width="11" height="13" rx="2"/><path d="M8 4V3h4v1M7.5 9h5M7.5 12.5h5"/></svg>';
// The pencil (edit) and check (done) icons.
const PENCIL = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M12.5 4.5l3 3L7 16H4v-3z"/></svg>';
const CHECK = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 10.5l3.5 3.5 7.5-8"/></svg>';

// Everything we keep for one dock.
type Dock = {
  side: Side;
  // The pill itself and the list of buttons inside it.
  el: HTMLElement;
  list: HTMLElement;
  // The edit panel (chips + typing box) and its parts.
  panel: HTMLElement;
  chips: HTMLElement;
  input: HTMLInputElement;
  // The pencil / check button.
  editBtn: HTMLButtonElement;
  // What is on this dock.
  items: Item[];
  // Is it slid out? Is it in edit mode? Is a file being dragged near it?
  shown: boolean;
  editing: boolean;
  dragging: boolean;
  // The waiting timers (undefined = none).
  dwell?: number;
  hide?: number;
};
const docks: Partial<Record<Side, Dock>> = {};

// The real icons of apps (a data URL), found by Rust the first time and remembered here. "" = Windows has none (a letter is shown instead).
const icons = new Map<string, string>();

// ---------- saved lists ----------

// The key in the browser storage for one side.
const storageKey = (side: Side): string => `lyrrs-notch-edge-${side}`;

// The list a side starts with: the LEFT dock is for Windows apps (empty, waiting for your apps), the RIGHT dock is for island functions (the three built-in buttons).
function defaultItems(side: Side): Item[] {
  return side === "right" ? [{ kind: "clipboard" }, { kind: "shazam" }, { kind: "record" }] : [];
}

// Read the saved list of a side. Anything wrong with it = the default list.
function loadItems(side: Side): Item[] {
  try {
    const text = localStorage.getItem(storageKey(side));
    // Nothing saved yet: the default.
    if (text === null) return defaultItems(side);
    const data: unknown = JSON.parse(text);
    if (!Array.isArray(data)) return defaultItems(side);
    const items: Item[] = [];
    for (const entry of data) {
      if (typeof entry !== "object" || entry === null) continue;
      const kind = (entry as { kind?: unknown }).kind;
      // The RIGHT dock only keeps island functions, the LEFT dock only keeps apps (an older saved list may have both).
      if (side === "right" && (kind === "clipboard" || kind === "shazam" || kind === "record")) items.push({ kind });
      else if (side === "left" && kind === "app") {
        const { target, label } = entry as { target?: unknown; label?: unknown };
        if (typeof target === "string" && target) items.push({ kind: "app", target, label: typeof label === "string" && label ? label : nameOf(target) });
      }
    }
    return items.slice(0, 12);
  } catch {
    return defaultItems(side);
  }
}

// Save the list of a side (a failing storage is ignored).
function saveItems(dock: Dock): void {
  try {
    localStorage.setItem(storageKey(dock.side), JSON.stringify(dock.items));
  } catch {
    // Not saved this time.
  }
}

// ---------- small helpers ----------

// A short name for an app, folder or link: the file name without its ending, or the site name.
function nameOf(target: string): string {
  const site = target.match(/^https?:\/\/(?:www\.)?([^/]+)/i);
  if (site) return site[1];
  const name = target.replace(/[\\/]+$/, "").split(/[\\/]/).pop() ?? target;
  return name.replace(/\.[^.]*$/, "") || name;
}

// Is this side switched on in the settings?
function enabled(side: Side): boolean {
  return getSetting(side === "left" ? "edgeLeft" : "edgeRight") !== "off";
}

// The dock's final place on screen (where it sits when it is shown), from its size.
function placeOf(dock: Dock): { x: number; y: number; width: number; height: number } {
  // The width it is GOING to have: offsetWidth would still be in the middle of the width animation right after edit mode starts.
  const width = dock.editing ? EDIT_WIDTH : dockWidth(readLook());
  const height = dock.el.offsetHeight;
  return { x: dock.side === "left" ? 0 : window.innerWidth - width, y: parseFloat(dock.el.style.top || "0"), width, height };
}

// Tell Rust where the dock is (0 x 0 when it is hidden, so it takes no clicks then).
function report(dock: Dock): void {
  if (!("__TAURI_INTERNALS__" in window)) return;
  const r = dock.shown ? placeOf(dock) : { x: 0, y: 0, width: 0, height: 0 };
  invoke("set_edge_rect", { slot: dock.side === "left" ? 0 : 1, x: r.x, y: r.y, width: r.width, height: r.height }).catch(() => {});
}

// Is the point inside the dock's final place, with this much room around it?
function near(dock: Dock, x: number, y: number, margin: number): boolean {
  const r = placeOf(dock);
  return x >= r.x - margin && x <= r.x + r.width + margin && y >= r.y - margin && y <= r.y + r.height + margin;
}

// ---------- building the dock ----------

// The icon of one item as HTML (a built-in picture, the app's real icon, or its first letter).
function iconOf(item: Item): string {
  if (item.kind === "shazam") return SHAZAM_ICON;
  if (item.kind === "record") return RECORD_ICON;
  if (item.kind === "clipboard") return tabIcon("clipboard") ?? CLIPBOARD_FALLBACK;
  // An app: the real icon when we have it, else a letter in a soft circle.
  const icon = icons.get(item.target);
  if (icon) return `<img class="ed-icon" alt="" draggable="false" src="${icon}">`;
  return `<span class="ed-letter"></span>`;
}

// Ask Rust for an app's real icon (once), then draw the dock again.
function fetchIcon(dock: Dock, target: string): void {
  if (icons.has(target) || !("__TAURI_INTERNALS__" in window)) return;
  // Mark it as asked (empty = none yet) so we never ask twice.
  icons.set(target, "");
  invoke<string | null>("shortcut_icon", { target })
    .then((url) => {
      if (url) {
        icons.set(target, url);
        render(dock);
      }
    })
    .catch(() => {});
}

// The text shown for an item.
function labelOf(item: Item): string {
  return item.kind === "app" ? item.label : BUILTIN.find((b) => b.kind === item.kind)!.label;
}

// What a click on an item does.
function run(dock: Dock, item: Item): void {
  if (item.kind === "clipboard") {
    openIsland();
    try {
      setTab("clipboard");
    } catch {
      // The Clipboard tab is off: the island just opens.
    }
  } else if (item.kind === "shazam") startShazam();
  else if (item.kind === "record") void record();
  else invoke("shortcut_open", { target: item.target }).catch(() => {});
  // The dock tucks away after an action (unless the setting says to stay).
  if (readLook().closeAfter) hideNow(dock);
}

// Hand the look settings to the CSS (button size, corners, strength, slide time, width, names).
function applyLook(dock: Dock): void {
  const look = readLook();
  const style = dock.el.style;
  style.setProperty("--ed-btn", `${look.button}px`);
  style.setProperty("--ed-radius", `${look.radius}px`);
  style.setProperty("--ed-alpha", `${Math.round(look.alpha * 100)}%`);
  style.setProperty("--ed-speed", `${look.speed}ms`);
  style.setProperty("--ed-width", `${dockWidth(look)}px`);
  dock.el.classList.toggle("names", look.names);
}

// Draw the whole dock again from its list: the buttons, the edit panel, the size and the place.
function render(dock: Dock): void {
  applyLook(dock);
  dock.el.classList.toggle("editing", dock.editing);
  // One row for each item.
  const rows = dock.items.map((item, index) => {
    const row = document.createElement("div");
    row.className = "ed-item";
    // The round button (icon).
    const button = document.createElement("button");
    button.type = "button";
    button.className = "ed-btn";
    button.title = labelOf(item);
    button.setAttribute("aria-label", labelOf(item));
    button.innerHTML = iconOf(item);
    // An app without an icon yet: its first letter, and ask Rust for the icon.
    const letter = button.querySelector(".ed-letter");
    if (letter && item.kind === "app") {
      letter.textContent = (item.label[0] ?? "?").toUpperCase();
      fetchIcon(dock, item.target);
    }
    // A click runs it (in edit mode the buttons only show, so a click does not start things by accident).
    button.addEventListener("click", () => {
      if (!dock.editing) run(dock, item);
    });
    // The name (shown in edit mode) and the red minus (edit mode).
    const name = document.createElement("span");
    name.className = "ed-name";
    name.textContent = labelOf(item);
    // With names always shown, a click on the name runs the button too.
    name.addEventListener("click", () => {
      if (!dock.editing) run(dock, item);
    });
    const minus = document.createElement("button");
    minus.type = "button";
    minus.className = "ed-minus";
    minus.setAttribute("aria-label", `Remove ${labelOf(item)}`);
    minus.textContent = "−";
    minus.addEventListener("click", () => {
      dock.items.splice(index, 1);
      saveItems(dock);
      render(dock);
    });
    row.append(button, name, minus);
    return row;
  });
  dock.list.replaceChildren(...rows);
  // The chips for built-in buttons that are not on this dock (edit mode). Only the RIGHT (functions) dock has them; the left dock is for apps.
  const missing = dock.side === "right" ? BUILTIN.filter((b) => !dock.items.some((item) => item.kind === b.kind)) : [];
  dock.chips.replaceChildren(
    ...missing.map((b) => {
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = "ed-chip";
      chip.textContent = `+ ${b.label}`;
      chip.addEventListener("click", () => {
        dock.items.push({ kind: b.kind });
        saveItems(dock);
        render(dock);
      });
      return chip;
    }),
  );
  // The pencil changes into a check while editing.
  dock.editBtn.innerHTML = dock.editing ? CHECK : PENCIL;
  dock.editBtn.title = dock.editing ? "Done" : "Edit";
  // The size depends on the items, so measure after drawing and put the dock at its height on the screen.
  layoutDock(dock);
}

// Put the dock at the chosen height of the screen edge and tell Rust where it is.
function layoutDock(dock: Dock): void {
  // Wait for the browser to apply the new width / content first.
  requestAnimationFrame(() => {
    const height = dock.el.offsetHeight;
    const percent = Number(getSetting(dock.side === "left" ? "edgeLeftPos" : "edgeRightPos"));
    dock.el.style.top = `${dockTop(percent, window.innerHeight, height)}px`;
    report(dock);
  });
}

// ---------- showing and hiding ----------

// Slide the dock out.
function show(dock: Dock): void {
  window.clearTimeout(dock.dwell);
  window.clearTimeout(dock.hide);
  dock.dwell = undefined;
  dock.hide = undefined;
  if (dock.shown || !enabled(dock.side)) return;
  dock.shown = true;
  dock.el.classList.add("show");
  layoutDock(dock);
}

// Slide the dock away now (edit mode ends too, the changes are already saved).
function hideNow(dock: Dock): void {
  window.clearTimeout(dock.dwell);
  window.clearTimeout(dock.hide);
  dock.dwell = undefined;
  dock.hide = undefined;
  if (!dock.shown) return;
  dock.shown = false;
  dock.editing = false;
  dock.dragging = false;
  dock.el.classList.remove("show", "drop");
  render(dock);
  report(dock);
}

// Slide the dock away a moment from now (unless the cursor comes back).
function hideSoon(dock: Dock): void {
  if (dock.hide !== undefined) return;
  dock.hide = window.setTimeout(() => hideNow(dock), readLook().hide);
}

// The cursor moved (page pixels). Decide for each dock: come out, stay, or go.
function pointer(x: number, y: number): void {
  // The touch zone, the wait and "where on the edge", read once per move.
  const look = readLook();
  for (const side of SIDES) {
    const dock = docks[side];
    if (!dock || !enabled(side)) continue;
    const r = placeOf(dock);
    // In the dock's height band (or anywhere, by setting), and touching the screen edge on its side.
    const inBand = look.wholeEdge || (y >= r.y - BAND && y <= r.y + r.height + BAND);
    const atEdge = side === "left" ? x <= look.zone : x >= window.innerWidth - look.zone - 1;
    if (!dock.shown) {
      // Resting on the edge long enough brings the dock out; leaving the spot cancels the wait.
      if (atEdge && inBand) {
        if (dock.dwell === undefined) dock.dwell = window.setTimeout(() => show(dock), look.dwell);
      } else {
        window.clearTimeout(dock.dwell);
        dock.dwell = undefined;
      }
      continue;
    }
    // Shown: it stays while the cursor is on it, a file is being dragged near it, or you are typing in its edit box.
    const typing = document.activeElement === dock.input;
    if (near(dock, x, y, 10) || (atEdge && inBand) || dock.dragging || typing) {
      window.clearTimeout(dock.hide);
      dock.hide = undefined;
    } else {
      hideSoon(dock);
    }
  }
}

// ---------- adding apps ----------

// Add an app, folder or link to a dock (when it is not there yet).
function addApp(dock: Dock, target: string): void {
  // Only the LEFT dock holds apps; the right dock is for island functions.
  if (dock.side !== "left") return;
  // Remove spaces and quote marks around the typed or dropped path (a path copied in Explorer often has quotes).
  const text = target.trim().replace(/^"+|"+$/g, "");
  if (!text || dock.items.some((item) => item.kind === "app" && item.target === text)) return;
  if (dock.items.length >= 12) return;
  dock.items.push({ kind: "app", target: text, label: nameOf(text) });
  saveItems(dock);
  render(dock);
}

// ---------- dragging files ----------

// The window's drag-and-drop events: a file dragged to the screen edge brings the dock out; dropping it on the dock keeps it as a clipboard card (or, in edit mode, adds it as an app).
function hookDrag(): void {
  try {
    getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "leave") {
          for (const side of SIDES) {
            const dock = docks[side];
            if (!dock) continue;
            dock.dragging = false;
            dock.el.classList.remove("drop");
            if (dock.shown) hideSoon(dock);
          }
          return;
        }
        // The position is in real screen dots; the page measures in CSS pixels.
        const ratio = window.devicePixelRatio || 1;
        const x = payload.position.x / ratio;
        const y = payload.position.y / ratio;
        for (const side of SIDES) {
          const dock = docks[side];
          if (!dock || !enabled(side)) continue;
          const r = placeOf(dock);
          const look = readLook();
          const inBand = look.wholeEdge || (y >= r.y - BAND && y <= r.y + r.height + BAND);
          // Near the screen edge on this side (a little more room than for the mouse, a drag is less exact).
          const atEdge = side === "left" ? x <= 28 : x >= window.innerWidth - 29;
          const over = dock.shown && near(dock, x, y, 6);
          if (payload.type === "drop") {
            dock.dragging = false;
            dock.el.classList.remove("drop");
            if (!over) continue;
            // Dropped on the dock: the LEFT (apps) dock adds each file, program, folder or link as an app; the RIGHT (functions) dock keeps the files as clipboard cards.
            if (side === "left") {
              for (const path of payload.paths) addApp(dock, path);
              // A short flash says "added".
              dock.el.classList.add("kept");
              window.setTimeout(() => dock.el.classList.remove("kept"), 600);
            } else {
              invoke("clipboard_add_files", { paths: payload.paths }).catch(() => {});
              // A short flash says "kept".
              dock.el.classList.add("kept");
              window.setTimeout(() => dock.el.classList.remove("kept"), 600);
              hideSoon(dock);
            }
            continue;
          }
          // "enter" or "over": a file near the edge brings the dock out, and over the dock it lights up.
          // ("Come out when dragging a file" can be switched off.)
          if (atEdge && inBand && look.dragShow) {
            dock.dragging = true;
            show(dock);
          }
          dock.dragging = dock.shown && (over || (atEdge && inBand));
          dock.el.classList.toggle("drop", over);
        }
      })
      .catch(() => {
        // No hook (a plain browser): dragging simply does nothing here.
      });
  } catch {
    // No Tauri here.
  }
}

// ---------- start ----------

// Make the pill and its parts for one side.
function makeDock(side: Side): Dock {
  const el = document.createElement("div");
  el.className = "ed-dock";
  el.dataset.side = side;
  const list = document.createElement("div");
  list.className = "ed-list";
  // The edit panel: chips for missing built-in buttons, and a box for a path or link.
  const panel = document.createElement("div");
  panel.className = "ed-panel";
  const chips = document.createElement("div");
  chips.className = "ed-chips";
  const row = document.createElement("div");
  row.className = "ed-addrow";
  const input = document.createElement("input");
  input.className = "ed-input";
  input.type = "text";
  input.placeholder = "Program path or link";
  input.spellcheck = false;
  const add = document.createElement("button");
  add.type = "button";
  add.className = "ed-add";
  add.textContent = "Add";
  row.append(input, add);
  panel.append(chips, row);
  // The pencil.
  const editBtn = document.createElement("button");
  editBtn.type = "button";
  editBtn.className = "ed-edit";
  el.append(list, panel, editBtn);
  const dock: Dock = { side, el, list, panel, chips, input, editBtn, items: loadItems(side), shown: false, editing: false, dragging: false };
  // Edit mode on / off.
  editBtn.addEventListener("click", () => {
    dock.editing = !dock.editing;
    render(dock);
  });
  // Adding by typing: the Add button or the Enter key.
  const submit = (): void => {
    addApp(dock, input.value);
    input.value = "";
  };
  add.addEventListener("click", submit);
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") submit();
  });
  // When the width animation ends the height can be different (chips wrap), so place and report it once more.
  el.addEventListener("transitionend", (event) => {
    if (event.target === el && event.propertyName === "width") layoutDock(dock);
  });
  // The dock keeps itself open while the cursor is on it (the cursor event does this too; this is a second way, for a browser without Rust).
  el.addEventListener("mouseenter", () => {
    window.clearTimeout(dock.hide);
    dock.hide = undefined;
  });
  return dock;
}

// Start the edge docks. main.ts calls this once.
export function initEdgeDock(): void {
  for (const side of SIDES) {
    const dock = makeDock(side);
    docks[side] = dock;
    (document.querySelector("#app") ?? document.body).append(dock.el);
    render(dock);
  }
  // The cursor position comes from Rust (it also comes while the window ignores clicks, which is exactly when the dock is hidden).
  if ("__TAURI_INTERNALS__" in window) {
    listenEvent<[number, number]>("cursor-pos", (event) => pointer(event.payload[0], event.payload[1])).catch(() => {});
  }
  hookDrag();
  // An Edge docks setting changed: redraw with it at once; a side switched off goes away.
  onSettingChange((id) => {
    if (!id.startsWith("edge")) return;
    for (const side of SIDES) {
      const dock = docks[side];
      if (!dock) continue;
      if (!enabled(side)) hideNow(dock);
      else render(dock);
    }
  });
  // The screen size changed: keep the docks at their height.
  window.addEventListener("resize", () => {
    for (const side of SIDES) {
      const dock = docks[side];
      if (dock) layoutDock(dock);
    }
  });
  // For the test page and the console: the cursor logic can be driven without Rust.
  (window as unknown as { __edgePointer?: typeof pointer }).__edgePointer = pointer;
}
