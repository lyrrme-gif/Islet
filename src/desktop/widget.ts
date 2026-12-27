import { invoke } from "@tauri-apps/api/core"; // Rust commands
// widget.ts: draws one desktop widget (clock, music or system), lets you drag it, and remembers where you put it.
import { currentMonitor, cursorPosition, getCurrentWindow, PhysicalPosition } from "@tauri-apps/api/window"; // this window
import { CATALOG } from "./catalog"; // every widget
import { LIVE } from "./live"; // the moving widgets
import { setSetting } from "../settingsStore"; // switch a widget off
import { makeGlass } from "./glass"; // the liquid glass
import { GLASSY, card as glassCard } from "./shapes"; // the glass widgets
import { addHandle } from "./size"; // resize by the corner
import { SKINS } from "./rainmeter"; // the see-through skins

const kind = location.hash.slice(1); // which widget this is
const card = document.getElementById("card")!; // the visible card
card.className = kind; // its look
const own = getCurrentWindow(); // this window
const PLACE = `islet-desk-${kind}`; // where its place is saved
const canvas = document.body.insertBefore(document.createElement("canvas"), card); // the glass sits behind
canvas.width = innerWidth * devicePixelRatio; canvas.height = innerHeight * devicePixelRatio; // sharp on scaled screens
const glass = kind in SKINS ? null : makeGlass(canvas); // only glass widgets use the desktop picture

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

// The settings are shared with the island window through the browser storage.
function setting(id: string): string {
  try { return String(JSON.parse(localStorage.getItem("islet-settings") ?? "{}")[id] ?? ""); } catch { return ""; } // read one value, empty when missing or broken
}

// ---- Clock: a classic round face, or big thin digits ----
function clock(): void {
  const ticks = Array.from({ length: 60 }, (_, i) => `<line class="${i % 5 ? "tick" : "hour-tick"}" x1="100" y1="${i % 5 ? 12 : 10}" x2="100" y2="${i % 5 ? 15 : 19}" transform="rotate(${i * 6} 100 100)"/>`).join(""); // the marks
  const numbers = [["XII", 100, 38], ["III", 166, 106], ["VI", 100, 174], ["IX", 34, 106]].map(([n, x, y]) => `<text x="${x}" y="${y}">${n}</text>`).join(""); // Roman numbers
  card.innerHTML = `<svg viewBox="0 0 200 200"><circle class="face" cx="100" cy="100" r="96"/>${ticks}${numbers}<line class="h" x1="100" y1="108" x2="100" y2="52"/><line class="m" x1="100" y1="112" x2="100" y2="30"/><line class="s" x1="100" y1="120" x2="100" y2="24"/><circle class="pin" cx="100" cy="100" r="4"/></svg><strong></strong><span></span>`;
  const hand = (name: string, degrees: number) => card.querySelector(`.${name}`)!.setAttribute("transform", `rotate(${degrees} 100 100)`); // turn a hand
  const tick = () => { // runs every second
    const now = new Date(); // the time now
    card.dataset.style = setting("deskClockStyle") === "digital" ? "digital" : "classic"; // which look
    hand("h", (now.getHours() % 12) * 30 + now.getMinutes() / 2); // hour hand
    hand("m", now.getMinutes() * 6 + now.getSeconds() / 10); // minute hand
    hand("s", now.getSeconds() * 6); // second hand
    card.querySelector("strong")!.textContent = now.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" }); // digits
    card.querySelector("span")!.textContent = now.toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" }); // date
  };
  tick(); // show it at once
  window.setInterval(tick, 1000); // then every second
}

// ---- The glass widgets: redraw the shapes once a minute, the words only when they change ----
function glassy(): void {
  const widget = GLASSY[kind]; // which one
  let minute = -1, words = ""; // what is shown now
  const tick = () => {
    const now = new Date(), html = widget.html(now); // the time and the words
    if (html !== words) card.innerHTML = words = html; // words changed
    if (now.getMinutes() !== minute) { minute = now.getMinutes(); glass!.shape((c) => widget.paint(c, now), kind === "time" || kind === "stack" ? 11 : 24); } // shapes changed
  };
  tick();
  window.setInterval(tick, 1000);
}
if (kind in SKINS) SKINS[kind](card); // no card and no glass
else if (kind in GLASSY) { document.body.className = "glassy"; glassy(); }
else { glass!.shape(glassCard); if (kind === "clock") clock(); else LIVE[kind]?.(card); } // these sit on a glass card
// The minus badge shown under the mouse: removes this widget.
const tools = document.body.appendChild(document.createElement("nav"));
tools.className = "tools";
tools.innerHTML = '<button aria-label="Remove this widget" title="Remove">\u2212</button>';
tools.children[0].addEventListener("click", () => { const row = CATALOG.find((r) => r[1] === kind); if (row) setSetting(row[0], "off"); }); // switch this one off
addHandle(); // resize by the corner
// Edit mode is switched in the tray menu; the island page writes it into the shared browser storage.
const editing = () => document.documentElement.classList.toggle("edit", localStorage.getItem("islet-desk-edit") === "1");
editing(); window.addEventListener("storage", editing);
