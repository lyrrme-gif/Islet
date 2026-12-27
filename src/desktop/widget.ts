import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { listen } from "@tauri-apps/api/event"; // Rust messages
// widget.ts: draws one desktop widget (music, wave or day), lets you drag it, and remembers where you put it.
import { currentMonitor, cursorPosition, getCurrentWindow, PhysicalPosition } from "@tauri-apps/api/window"; // this window
import { CATALOG } from "./catalog"; // every widget
import { LIVE } from "./live"; // the moving widgets
import { getSetting, onSettingChange, setSetting } from "../settingsStore"; // read, hear and change settings
import { makeGlass } from "./glass"; // the liquid glass
import { makeFilm } from "./film"; // the live video behind the glass
import { card as glassCard } from "./shapes"; // the glass card's shape
import { addHandle } from "./size"; // resize by the corner
import { SKINS } from "./rainmeter"; // the see-through skins

const kind = location.hash.slice(1); // which widget this is
const card = document.getElementById("card")!; // the visible card
card.className = kind; // its look
const own = getCurrentWindow(); // this window
const PLACE = `islet-desk-${kind}`; // where its place is saved
const canvas = document.body.insertBefore(document.createElement("canvas"), card); // the glass sits behind
canvas.width = innerWidth * devicePixelRatio; canvas.height = innerHeight * devicePixelRatio; // sharp on scaled screens
const style = String(getSetting(`deskStyle_${kind}`) ?? "plain"); // black, glass or frost; "plain" for the widgets without a choice
document.documentElement.classList.add(`style-${style}`); // widget.css draws the black card
const glass = style === "glass" || style === "frost" ? makeGlass(canvas, style === "frost") : null; // only glass looks use the desktop picture
onSettingChange((id) => { if (id === `deskStyle_${kind}`) location.reload(); }); // another look: draw again from the start

// Never over the taskbar (the wave is the exception, see the first line): if the bottom edge is below the free part of the screen, move up.
async function keepAboveTaskbar(): Promise<void> {
  if (kind === "visualizer") return void invoke("desk_sink"); // the wave may go down behind the taskbar: just keep it at the back
  const screen_ = await currentMonitor(), at = await own.outerPosition(), size = await own.outerSize(); // all in screen dots
  if (!screen_) return; // no screen to compare with
  const lowest = screen_.workArea.position.y + screen_.workArea.size.height - size.height; // the lowest allowed top edge
  if (at.y > lowest) await own.setPosition(new PhysicalPosition(at.x, lowest)); // lift it
}
let settle = 0; // waits for a drag to stop

// Put it back where it was left, then remember every move.
async function keepPlace(): Promise<void> {
  try {
    const saved = JSON.parse(localStorage.getItem(PLACE) ?? "null") as { x: number; y: number } | null; // last place
    if (saved) await own.setPosition(new PhysicalPosition(saved.x, saved.y)); // go there
  } catch { /* a broken or missing place: stay at the start place */ }
  await own.onMoved(({ payload }) => { glass?.move(payload.x, payload.y); void glass?.shoot(); localStorage.setItem(PLACE, JSON.stringify({ x: payload.x, y: payload.y })); clearTimeout(settle); settle = window.setTimeout(() => void keepAboveTaskbar(), 300); }); // slide the glass, save the place, lift it off the taskbar
  await keepAboveTaskbar(); // a place saved earlier may cover the taskbar
  const at = await own.innerPosition(); // where we are now
  glass?.move(at.x, at.y);
  await glass?.shoot(); // the first picture
}
void keepPlace(); // start it
// The glass follows the wallpaper: picture after picture while a live one moves (the "Live glass" switch), else only when the wallpaper changes.
const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));
let covered = false; // is a maximised window over this widget?
async function followWallpaper(): Promise<void> {
  let seen = ""; // the desktop as last looked at
  const film = kind === "music" ? makeFilm(glass!) : null; // only the music widget plays the video (for now)
  for (;;) {
    if (covered) { film?.stop(); await pause(500); continue; } // nobody sees the glass: no pictures, no video
    const now = await invoke<string>("desk_wall").catch(() => seen);
    const live = now.startsWith("live") && getSetting("deskGlassLive") === "on"; // should the glass move?
    const smooth = live && getSetting("deskGlassVideo") === "on"; // the user chose video over pictures
    if (!smooth) film?.stop(); // pictures chosen: let the video go
    if (smooth && film?.follow(now.slice(5))) await pause(250); // the video draws itself: just keep it in step
    else if (live) { const began = performance.now(); await glass!.shoot(); await pause(Math.max(0, 16 - (performance.now() - began))); } // as fast as Windows hands over the pictures, up to 60 a second (user wants it as smooth as possible)
    else {
      film?.stop(); // no live wallpaper: let the video go
      if (seen && now !== seen) { await glass!.shoot(); await pause(1500); await glass!.shoot(); } // Windows fades to the new one: look again after
      await pause(1000);
    }
    seen = now;
  }
}
if (glass) void followWallpaper();
// The water edge (a switch in the widget menu): the glass swells toward the cursor. Looks often while it moves, rarely when the cursor is away.
async function followCursor(): Promise<void> {
  for (;;) {
    const on = getSetting("deskGlassWater") === "on";
    const busy = glass!.pointer(on ? await cursorPosition().catch(() => null) : null);
    await pause(busy ? 16 : on ? 120 : 500);
  }
}
if (glass) void followCursor();
// Resting: every widget rests behind a maximised window. The wave's "Desktop only": hidden while an app is in front, like the island. Edit mode always shows it, so it can be moved.
async function followFront(): Promise<void> {
  let onDesktop = await invoke<boolean>("foreground_desktop").catch(() => true); // what is in front now
  await listen<boolean>("foreground-desktop", ({ payload }) => { onDesktop = payload; }); // and every change
  const apply = async () => {
    covered = await invoke<boolean>("desk_covered").catch(() => false); // behind a maximised window?
    const away = kind === "visualizer" && getSetting("waveVisibility") === "desktop" && !onDesktop && !document.documentElement.classList.contains("edit"); // the wave's "Desktop only"
    document.body.style.visibility = covered || away ? "hidden" : ""; // hidden things are not painted
  };
  window.setInterval(() => void apply(), 200); // also picks up the setting and edit mode
}
void followFront();
// Any change of size: redraw the glass to fit and keep taking pictures, so the background is never behind.
let frame = 0; // one redraw per screen frame is enough
window.addEventListener("resize", () => { cancelAnimationFrame(frame); frame = requestAnimationFrame(() => { glass?.fit(); void glass?.shoot(); }); });
if (kind === "visualizer") window.setInterval(() => void invoke("desk_sink"), 1000); // stay behind the taskbar, whatever happens
// Holding a widget in edit mode (moving or resizing it) hides the gallery until the button is let go.
document.addEventListener("pointerdown", (e) => { if (e.button === 0 && document.documentElement.classList.contains("edit") && !(e.target as Element).closest("button, input, textarea, label")) void invoke("desk_hold"); }, true); // "true": heard before the drag starts
// Drag from anywhere except a button.
card.addEventListener("mousedown", (e) => { if (kind !== "visualizer" && e.button === 0 && document.documentElement.classList.contains("edit") && !(e.target as Element).closest("button, input, textarea, label")) { void glass?.shoot(); void own.startDragging(); } }); // one new picture per drag

// The wave is moved by hand: during Windows' own window drag the mouse cannot go down past the taskbar.
if (kind === "visualizer") card.addEventListener("pointerdown", async (down) => {
  if (down.button !== 0 || !document.documentElement.classList.contains("edit")) return; // left button, edit mode only
  card.setPointerCapture(down.pointerId); // keep hearing the mouse outside the window
  let held = true, busy = false; // button still down, a move still running
  card.onpointerup = card.onpointercancel = () => { held = false; card.onpointermove = null; }; // let go
  const from = await cursorPosition(), at = await own.outerPosition(), size = await own.outerSize(), screen_ = await currentMonitor(); // where it all began
  const lowest = screen_ ? screen_.position.y + screen_.size.height - Math.round(size.height * 0.7) : Infinity; // the wave's flat edge (140 of 200) stops at the screen's bottom
  card.onpointermove = async () => {
    if (busy || !held) return; // one move at a time
    busy = true;
    const now = await cursorPosition();
    await own.setPosition(new PhysicalPosition(at.x + now.x - from.x, Math.min(lowest, at.y + now.y - from.y))); // follow the mouse
    busy = false;
  };
});

(SKINS[kind] ?? LIVE[kind])?.(card); // fill the card
glass?.shape(glassCard); // the glass behind it, if this look has one
// The minus badge shown under the mouse: removes this widget.
const tools = document.body.appendChild(document.createElement("nav"));
tools.className = "tools";
tools.innerHTML = '<button aria-label="Remove this widget" title="Remove">\u2212</button>';
tools.children[0].addEventListener("click", () => { const row = CATALOG.find((r) => r[1] === kind); if (row) setSetting(row[0], "off"); }); // switch this one off
addHandle(); // resize by the corner
// Edit mode is switched in the tray menu; the island page writes it into the shared browser storage.
const editing = () => document.documentElement.classList.toggle("edit", localStorage.getItem("islet-desk-edit") === "1");
editing(); window.addEventListener("storage", editing);
