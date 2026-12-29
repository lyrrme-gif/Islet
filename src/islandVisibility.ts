// islandVisibility.ts: the setting "Island visibility" (task 106). It decides when the island is on screen at all.
// 1) "Desktop only": inside an app the island hides like the Hidden idle look (thin line, rest on the top edge to bring it out), and it is shown while the desktop is in front.
// Rust (foreground.rs) says whether the desktop or an app is in front. notch.ts does the sliding (setFullAway).

// invoke = call a Rust command; listen = hear a message from Rust.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// The settings: read now and hear about changes.
import { getSetting, onSettingChange } from "./settingsStore";
// The island's state (closed, open ...).
import { state } from "./state";
// The two switches that slide the island away.
import { wake, setFullAway, closeForDrop } from "./notch";

// True while the desktop (or the taskbar) is in front. It starts true, like foreground.rs, so the island is shown until we know better.
let onDesktop = true;
// The newest cursor place Rust sent ([x, y]). null = none yet. Kept so a cursor that is RESTING can be checked again when the front window flips (task 108).
let lastCursor: [number, number] | null = null;
// The island's mode the last time it changed, to notice "was open, now closed" (task 110).
let previousMode = state.mode;

// true while one of the listed games is the window in front (gamemode.rs tells us).
let gaming = false;

// FULL SCREEN (task 111). true while an app fills the whole screen (Rust says so).
let fullscreen = false;
// true while the island is out in full screen because the cursor was held on its spot.
let fullOut = false;
// The waiting "come out" or "go back" timer of full screen (undefined = none).
let fullTimer: number | undefined;

// Must the island be tucked away (thin line, top edge brings it out) right now? Used for full screen and for "Desktop only".
function fullRule(): boolean {
  // In a game only the game switch decides: never hide, unless "Hide in games" is on.
  if (gaming && getSetting("gameModeEnabled") === "on") return getSetting("gameModeHide") === "on";
  // "Desktop only": tucked whenever an app is in front.
  if (options().desktopOnly) return !onDesktop;
  // Otherwise: tucked in full screen, when that switch is on.
  return fullscreen && getSetting("islandFullscreenHide") !== "off";
}

// Stop the full screen timer.
function cancelFull(): void {
  // Cancel it (does nothing when none is waiting).
  window.clearTimeout(fullTimer);
  // Forget its number.
  fullTimer = undefined;
}

// In full screen the island is away unless it was held out or it is open.
function fullApply(): void {
  // Slide it away or bring it back.
  setFullAway(!fullOut && state.mode !== "open");
}

// Is the cursor still on the island that is out in full screen? The top edge zone that woke it (160 pixels each side of the middle, see main.rs) and the pills count too.
function onIsland(x: number, y: number): boolean {
  // The island's place.
  const box = shapeRect();
  // Half of its width, but never less than the wake zone.
  const inZone = box !== null && y <= box.bottom && Math.abs(x - window.innerWidth / 2) <= Math.max((box.right - box.left) / 2, 160);
  // Or on a pill beside it.
  return inZone || Array.from(document.querySelectorAll('.side-pill, #side-layer [data-show="true"]')).some((pill) => within(pill.getBoundingClientRect(), x, y));
}

// The cursor moved while the full screen rule is in charge. Coming out is the top edge's job (notch.ts); here we only send it back.
function fullMoved(x: number, y: number): void {
  // Tucked away already, open, or still on it: nothing to send back.
  if (!fullOut || state.mode === "open" || onIsland(x, y)) return cancelFull();
  // Already counting.
  if (fullTimer !== undefined) return;
  // Go back a short moment after leaving, so a wobble does not count.
  fullTimer = window.setTimeout(() => {
    // The timer is spent.
    fullTimer = undefined;
    // Tuck it away.
    fullOut = false;
    fullApply();
  }, 600);
}

// Read the setting, with safe fallbacks.
function options(): { desktopOnly: boolean } {
  // "desktop" = the island shows only on the desktop.
  const desktopOnly = getSetting("islandVisibility") === "desktop";
  // Give the answer back.
  return { desktopOnly };
}

// Where the island SETTLES, as four edges, worked out from the size notch.ts asked for. The picture on screen may still be sliding or growing, so we do not measure it (tasks 108 and 110). null when there is no island yet.
function shapeRect(): { left: number; top: number; right: number; bottom: number } | null {
  // The island box; notch.ts writes its final width and height on it at once.
  const island = document.getElementById("notch");
  // The final width and height.
  const width = parseFloat(island?.style.width ?? "");
  const height = parseFloat(island?.style.height ?? "");
  // Not there yet: no answer.
  if (!width || !height) return null;
  // The page's size variables.
  const root = getComputedStyle(document.documentElement);
  // The empty space above the island (0 when attached).
  const gap = parseFloat(root.getPropertyValue("--notch-gap")) || 0;
  // The shoulders of the attached look stick out on both sides.
  const shoulder = state.look === "floating" ? 0 : parseFloat(root.getPropertyValue("--notch-shoulder")) || 0;
  // Half of the full width.
  const half = width / 2 + shoulder;
  // The island is always in the middle of the window.
  return { left: window.innerWidth / 2 - half, top: gap, right: window.innerWidth / 2 + half, bottom: gap + height };
}

// The island's SPOT for "is the cursor still on it": the island plus the empty strip above it (the floating look has a gap there, 0 when attached) (task 134).
function areaRect(): { left: number; top: number; right: number; bottom: number } | null {
  // The island body.
  const box = shapeRect();
  // No island yet: no spot.
  if (!box) return null;
  // The same sides, but reaching up to the top of the screen.
  return { left: box.left, top: 0, right: box.right, bottom: box.bottom };
}

// Is the point (x, y) inside these four edges?
function within(box: { left: number; top: number; right: number; bottom: number }, x: number, y: number): boolean {
  // All four sides must agree.
  return x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
}

// Work out everything again from the settings and the front window. Called when a setting changes and when the front window flips.
function refresh(): void {
  // Tell the other parts (edge docks) whether the full screen rule is on (task 112).
  // The edge docks keep following full screen, also in a game.
  document.documentElement.dataset.fullscreen = String(fullRule() || (fullscreen && getSetting("islandFullscreenHide") !== "off"));
  // The full screen rule (task 111).
  if (fullRule()) {
    fullApply();
    return;
  }
  // No full screen rule: forget its state and show the island.
  cancelFull();
  fullOut = false;
  setFullAway(false);
}

// The cursor moved (Rust sends its place in CSS pixels, about as often as the mouse moves).
function cursorMoved(x: number, y: number): void {
  // A WhatsApp pop-up is there to be clicked: reaching for it must not send the island away (task 147).
  if (document.querySelector("#whatsapp-popup.on")) return;
  // Only the full screen rule (and "Desktop only") cares where the cursor is.
  if (fullRule()) fullMoved(x, y);
}

// Start everything. main.ts calls this once.
export function initIslandVisibility(): void {
  // Outside the desktop window (a plain browser tab) there is no Rust to ask, so do nothing at all.
  if (!("__TAURI_INTERNALS__" in window)) return;
  // Ask Rust once who is in front right now, so we do not wait for the first message. An error is ignored (we keep "desktop").
  invoke<boolean>("foreground_desktop").then((value) => {
    // Remember the answer and update the island.
    onDesktop = value;
    refresh();
  }).catch(() => {});
  // Ask once if an app is in full screen already.
  invoke<boolean>("foreground_fullscreen").then((value) => {
    fullscreen = value;
    refresh();
  }).catch(() => {});
  // A game came to the front, went behind or closed.
  listen<{ on: boolean; front: boolean }>("game-changed", (event) => {
    // Is a game in front now?
    gaming = event.payload.on && event.payload.front;
    // Start from a clean state.
    fullOut = false;
    cancelFull();
    // "Hide in games": an open island must not stay over the game.
    if (gaming && fullRule()) closeForDrop();
    refresh();
  }).catch(() => {});
  // Full screen started or ended.
  listen<boolean>("foreground-fullscreen", (event) => {
    // Nothing new.
    if (event.payload === fullscreen) return;
    // Remember it and start from "hidden".
    fullscreen = event.payload;
    fullOut = false;
    cancelFull();
    // An island left open must not stay on top of the video or game.
    if (fullRule()) closeForDrop();
    refresh();
  }).catch(() => {});
  // Rust sends "foreground-desktop" (true / false) whenever the front window flips between the desktop and an app.
  listen<boolean>("foreground-desktop", (event) => {
    // Remember the new answer.
    onDesktop = event.payload;
    // "Desktop only" and you just went into an app: start tucked, and close an open island (task 118).
    if (options().desktopOnly && !onDesktop) {
      cancelFull();
      fullOut = false;
      closeForDrop();
    }
    // Update the island.
    refresh();
    // The cursor may be resting on the island's spot while you switch into an app: no new "cursor-pos" comes then, so check its last place now (task 108).
    if (lastCursor) cursorMoved(lastCursor[0], lastCursor[1]);
  }).catch(() => {});
  // The top edge woke a hidden island.
  window.addEventListener("notch-woken-by-edge", () => {
    // In full screen: bring the tucked island out (task 115).
    if (fullRule()) {
      cancelFull();
      fullOut = true;
      fullApply();
    }
  });
  // Rust sends the cursor place as [x, y].
  listen<[number, number]>("cursor-pos", (event) => {
    // Remember the place for the re-check above.
    lastCursor = event.payload;
    // React to the move.
    cursorMoved(event.payload[0], event.payload[1]);
  }).catch(() => {});
  // A change of one of our settings: work everything out again.
  onSettingChange((id) => {
    // Only our own settings matter.
    if (id === "islandVisibility" || id === "islandFullscreenHide" || id === "gameModeHide" || id === "gameModeEnabled") refresh();
  });
  // The island opened or closed: the full screen rule follows.
  window.addEventListener("notch-mode-changed", () => {
    // Full screen: an open island shows; a just closed one stays only while the cursor is still on it.
    if (fullRule() && previousMode !== state.mode) {
      cancelFull();
      if (previousMode === "open") {
        const box = areaRect();
        fullOut = box !== null && lastCursor !== null && within(box, lastCursor[0], lastCursor[1]);
      }
      fullApply();
    }
    // Full screen, out, and the idle time passed (mini or hidden). Cursor still on it: keep it out. Cursor gone: tuck it away.
    if (fullRule() && fullOut && (state.mode === "mini" || state.mode === "hidden")) {
      if (lastCursor && onIsland(lastCursor[0], lastCursor[1])) window.setTimeout(wake, 0);
      else {
        cancelFull();
        fullOut = false;
        fullApply();
      }
    }
    // Remember the mode for next time.
    previousMode = state.mode;
  });
  // Use the saved settings right away.
  refresh();
}
