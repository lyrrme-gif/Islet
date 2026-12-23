// settingsStage.ts: the LIVE STAGE on top of the settings pages: your real island at its real size, in a box only as big as what it shows, with buttons to play what this page is about.

// The store: the dragged dock height is saved from here (the preview itself saves nothing).
import { setSetting } from "./settingsStore";
import { SCREEN_GAP } from "./edgeLook"; // the room a dock keeps from the top and bottom

export const live = { busy: false }; // true while a slider or a preview dock is dragged: the settings page must not rebuild then

type Island = Window & { islandScenes?: (page: string) => string[]; islandPlay?: (page: string, index: number) => void; islandClick?: () => void }; // what previewBoot.ts offers

const stage = document.createElement("div"); // built once, so the island never restarts
stage.id = "stage";
stage.innerHTML = '<div class="screen"><iframe src="/index.html?preview" title="Live preview of your island" tabindex="-1"></iframe></div><div class="chips"></div>';
const screen = stage.querySelector<HTMLElement>(".screen")!;
const frame = stage.querySelector("iframe")!;
const chips = stage.querySelector<HTMLElement>(".chips")!;
frame.style.pointerEvents = "none"; // no click or hover reaches the island itself, so nothing inside can be used
screen.addEventListener("click", () => (frame.contentWindow as Island).islandClick?.()); // the box hears the click and passes on just "open / close"
const WIDE = 900; // the island's pretend screen is this wide (the same as #stage iframe in settingsLook.css)
const EDGE = 24; // free room around what is shown
const NARROW = 480; // the pretend screen of the Edge docks page: narrow, so both docks fit at their real size

const docks = (): HTMLElement[] => [...(frame.contentDocument?.querySelectorAll<HTMLElement>(".ed-dock:not(.away)") ?? [])]; // the docks that exist in the preview

function shown(part: Element): boolean { // is this piece really on the screen?
  const r = part.getBoundingClientRect(); // where it is
  const look = frame.contentWindow!.getComputedStyle(part); // how it is drawn
  return r.width > 1 && r.height > 1 && look.visibility !== "hidden" && Number(look.opacity) > 0.05; // has a size and can be seen
}

function fit(): void { // make the box as big as what the island shows now
  const inside = frame.contentDocument; // the page inside the preview
  if (stage.hidden || !inside?.body) return; // nothing to measure
  if (page === "edge") { // the docks sit on the screen edges: show the whole small screen
    const high = Math.min(520, Math.max(340, ...docks().map((d) => d.offsetHeight + 120))); // room to move the tallest dock
    frame.style.width = `${NARROW}px`; // the narrow screen
    frame.style.height = `${high}px`; // and its height
    const size = Math.min(1, stage.clientWidth / NARROW); // real size when it fits
    screen.style.width = `${NARROW * size}px`; // the box follows
    screen.style.height = `${high * size}px`; // both ways
    frame.style.transform = `scale(${size})`; // nothing to slide
    return;
  }
  frame.style.width = frame.style.height = ""; // other pages: the normal pretend screen
  const all = (which: string) => [...inside.querySelectorAll(which)].filter(shown).map((part) => part.getBoundingClientRect()); // the visible pieces
  const words = all("#subtitles"); // subtitles sit at the bottom of the screen
  const parts = words.length ? words : all("#notch, #dock, .side-pill, .sc-group, #gamemode-light"); // show the words alone, else the island and what hangs on it
  if (!parts.length) return; // keep the last size
  const half = Math.max(...parts.map((r) => Math.max(WIDE / 2 - r.left, r.right - WIDE / 2))) + EDGE; // the island stays in the middle
  const top = words.length ? Math.min(...words.map((r) => r.top)) - EDGE : 0; // the island keeps the screen's top edge
  const tall = Math.max(...parts.map((r) => r.bottom)) + EDGE - top; // down to the lowest piece
  const scale = Math.min(1, stage.clientWidth / (half * 2)); // real size, smaller only when the window is too narrow
  screen.style.width = `${half * 2 * scale}px`; // the box's width
  screen.style.height = `${tall * scale}px`; // the box's height
  frame.style.transform = `scale(${scale}) translate(${half - WIDE / 2}px, ${-top}px)`; // slide the pretend screen so the shown part is in the box
}
window.setInterval(fit, 60); // follow the island while it grows and shrinks

let page = ""; // the page shown

// DRAGGING A DOCK up or down on the Edge docks page: the box hears the mouse, the height setting follows, and the real dock in the preview moves with it.
function point(event: PointerEvent): { x: number; y: number } { // the mouse, measured on the pretend screen
  const r = frame.getBoundingClientRect(); // where the pretend screen is
  const size = r.width / frame.offsetWidth; // how much it is shrunk
  return { x: (event.clientX - r.left) / size, y: (event.clientY - r.top) / size }; // in the preview's own pixels
}
function dockAt(event: PointerEvent): HTMLElement | undefined { // the dock under the mouse, if any
  if (page !== "edge") return undefined; // only that page has docks
  const { x, y } = point(event); // where the mouse is
  return docks().find((d) => { const r = d.getBoundingClientRect(); return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom; }); // the first dock that holds that spot
}
let held: { dock: HTMLElement; grab: number } | undefined; // the dock being dragged, and where it was taken
screen.addEventListener("pointerdown", (event) => { // the mouse goes down on the box
  const dock = dockAt(event); // on a dock?
  if (!dock) return; // no: nothing to drag
  event.preventDefault(); // no text selection
  held = { dock, grab: point(event).y - dock.getBoundingClientRect().top }; // remember the dock and the spot
  screen.setPointerCapture(event.pointerId); // keep hearing the mouse outside the box
  live.busy = true; // the page must not rebuild now
});
screen.addEventListener("pointermove", (event) => { // every mouse move
  screen.style.cursor = held ? "grabbing" : dockAt(event) ? "grab" : ""; // show that a dock can be taken
  if (!held) return; // nothing held
  const free = Math.max(1, frame.offsetHeight - held.dock.offsetHeight - SCREEN_GAP * 2); // how far this dock can move
  const percent = Math.round(((point(event).y - held.grab - SCREEN_GAP) / free) * 100); // where it is wanted, 0 to 100
  setSetting(held.dock.dataset.side === "left" ? "edgeLeftPos" : "edgeRightPos", percent); // the store keeps it inside the limits
});
screen.addEventListener("lostpointercapture", () => { // let go
  held = undefined; // forget the dock
  live.busy = false; // the page may rebuild again
});
let tour: number | undefined; // plays the scenes one after another until you pick one

function play(index: number): void {
  (frame.contentWindow as Island).islandPlay?.(page, index);
  [...chips.children].forEach((chip, i) => chip.classList.toggle("on", i === index));
}

function begin(): void { // fill the buttons and start the tour
  clearInterval(tour);
  const names = (frame.contentWindow as Island).islandScenes?.(page);
  if (!names) return void (tour = window.setTimeout(begin, 200)); // the island is still starting
  chips.replaceChildren(...names.map((name, i) => {
    const chip = document.createElement("button");
    chip.type = "button";
    chip.textContent = name;
    chip.addEventListener("click", () => { clearInterval(tour); play(i); });
    return chip;
  }));
  chips.hidden = names.length < 2; // one scene needs no button
  let at = 0;
  play(0);
  if (names.length > 1) tour = window.setInterval(() => play((at = (at + 1) % names.length)), 3800);
}

export function showStage(before: HTMLElement, next: string): void { // called on every redraw of a page
  if (!stage.isConnected) before.before(stage);
  stage.hidden = !next;
  if (next === page) return;
  page = next;
  screen.classList.toggle("clickable", page === "island"); // only the Appearance preview answers a click
  if (page) begin();
  else clearInterval(tour);
}
