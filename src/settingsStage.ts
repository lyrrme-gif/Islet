// settingsStage.ts: the LIVE STAGE on top of the settings pages: your real island at its real size, in a box only as big as what it shows, with buttons to play what this page is about.

// The store: what you drag in the preview is saved from here (the preview itself saves nothing).
import { getSetting, setSetting } from "./settingsStore";
import { SETTINGS } from "./settings"; // the options and defaults of each setting
import { SCREEN_GAP } from "./edgeLook"; // the room a dock keeps from the top and bottom

export const live = { busy: false }; // true while a slider or a preview dock is dragged: the settings page must not rebuild then

type Island = Window & { islandScenes?: (page: string) => string[]; islandPlay?: (page: string, index: number) => void; islandClick?: () => void; islandSeek?: (share: number) => void }; // what previewBoot.ts offers

const stage = document.createElement("div"); // built once, so the island never restarts
stage.id = "stage";
stage.innerHTML = '<div class="screen"><iframe src="/index.html?preview" title="Live preview of your island" tabindex="-1"></iframe></div><div class="chips"></div>';
const screen = stage.querySelector<HTMLElement>(".screen")!;
const frame = stage.querySelector("iframe")!;
const chips = stage.querySelector<HTMLElement>(".chips")!;
frame.style.pointerEvents = "none"; // no click or hover reaches the island itself, so nothing inside can be used
frame.style.opacity = "0"; // unseen until the island inside is ready (no half loaded parts)
frame.style.transition = "opacity 200ms"; // then it fades in
screen.addEventListener("click", () => (frame.contentWindow as Island).islandClick?.()); // the box hears the click and passes on just "open / close"
const WIDE = 900; // the island's pretend screen is this wide (the same as #stage iframe in settingsLook.css)
const EDGE = 24; // free room around the subtitles
const BOX_WIDE = 680; // the preview box: one fixed width
const BOX_TALL = 250; // and one fixed height: the tallest scene (open island + dock) is 226
const NARROW = 480; // the pretend screen of the Edge docks page: narrow, so both docks fit at their real size

const docks = (): HTMLElement[] => [...(frame.contentDocument?.querySelectorAll<HTMLElement>(".ed-dock:not(.away)") ?? [])]; // the docks that exist in the preview

function shown(part: Element): boolean { // is this piece really on the screen?
  const r = part.getBoundingClientRect(); // where it is
  const look = frame.contentWindow!.getComputedStyle(part); // how it is drawn
  return r.width > 1 && r.height > 1 && look.visibility !== "hidden" && Number(look.opacity) > 0.05; // has a size and can be seen
}

function fit(): void { // the box has ONE size; only the picture inside it moves
  const inside = frame.contentDocument; // the page inside the preview
  if (stage.hidden || !inside?.body) return; // nothing to measure
  const zoom = Math.min(1, stage.clientWidth / BOX_WIDE); // real size, smaller only when the window is too narrow
  screen.style.width = `${BOX_WIDE * zoom}px`; // always the same width
  screen.style.height = `${BOX_TALL * zoom}px`; // and the same height
  if (page === "edge") { // the docks sit on the screen edges: show the whole small screen, shrunk to fit the box
    const high = Math.min(520, Math.max(340, ...docks().map((d) => d.offsetHeight + 120))); // room to move the tallest dock
    frame.style.width = `${NARROW}px`; // the narrow screen
    frame.style.height = `${high}px`; // and its height
    const size = Math.min(1, BOX_TALL / high) * zoom; // shrink until the height fits
    frame.style.transform = `translate(${(BOX_WIDE * zoom - NARROW * size) / 2}px, 0) scale(${size})`; // in the middle of the box
    return; // the docks page is done
  }
  frame.style.width = frame.style.height = ""; // other pages: the normal pretend screen
  const words = [...inside.querySelectorAll("#subtitles")].filter(shown).map((part) => part.getBoundingClientRect()); // subtitles sit at the bottom of the screen
  const top = words.length ? Math.max(...words.map((r) => r.bottom)) + EDGE - BOX_TALL : 0; // show them, else keep the screen's top edge
  const parts = [...inside.querySelectorAll("#notch, #dock")].filter(shown).map((part) => part.getBoundingClientRect()); // the island and the dock under it
  const bottom = Math.max(0, ...parts.map((r) => r.bottom)), wide = Math.max(0, ...parts.map((r) => r.width)); // how far down and how wide they reach
  const small = words.length ? 1 : Math.min(1, (BOX_TALL - 6) / Math.max(1, bottom), (BOX_WIDE - 12) / Math.max(1, wide)); // shrink a tall or wide tab (Wallpaper) so none of it is cut off
  frame.style.transform = `scale(${zoom * small}) translate(${BOX_WIDE / (2 * small) - WIDE / 2}px, ${-top}px)`; // the island stays in the middle
}
window.setInterval(fit, 16); // follow the island while it grows and shrinks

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
  if (page !== "edge") return; // the other pages have their own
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
// THE IDLE AND MUSIC PAGES: the real closed pill is edited. Drag a part left, middle or right, drag it below the pill to remove it, click it for its next style.
type Part = { label: string; find: string; place: string; style: string }; // its name, where it is in the island, and its two settings
const EDITS: Record<string, Part[]> = { // the parts of the pill on each of those pages
  idle: [ // the resting pill
    { label: "Clock", find: "#idle #idle-part-clock", place: "idleClockPlace", style: "idleClockStyle" },
    { label: "Date", find: "#idle #idle-part-date", place: "idleDatePlace", style: "idleDateFormat" },
    { label: "Battery", find: "#idle #idle-part-battery", place: "idleBatteryPlace", style: "idleBatteryStyle" },
    { label: "Weather", find: "#idle #idle-part-weather", place: "idleWeatherPlace", style: "idleWeatherStyle" },
  ],
  music: [ // the music pill
    { label: "Album art", find: "#music-popup .mu-artwrap", place: "musicArtPlace", style: "musicArtStyle" },
    { label: "Song name", find: "#music-popup .mu-text", place: "musicTextPlace", style: "musicText" },
    { label: "Wave", find: "#music-popup .mu-wave", place: "musicWavePlace", style: "musicWaveStyle" },
  ],
};
export const PILL_PLACES = Object.values(EDITS).flat().map((part) => part.place); // these get no drop-down row: the pill edits them

// THE MUSIC TAB'S TIME LINE: press on it and drag, and the pretend song moves, so the line can be seen at any place.
function lineAt(event: PointerEvent): DOMRect | undefined { // the time line under the mouse, if any
  if (page !== "music") return undefined; // only that page has it
  const line = frame.contentDocument?.querySelector(".mt-line"); // the line in the preview
  if (!line || frame.contentDocument!.querySelector<HTMLElement>("#notch")?.dataset.mode !== "open") return undefined; // the island is closed: no line
  const r = line.getBoundingClientRect(); // where it is
  const { x, y } = point(event); // where the mouse is
  return x >= r.left - 6 && x <= r.right + 6 && y >= r.top - 4 && y <= r.bottom + 4 ? r : undefined; // a little room around it
}
let seeking = false; // true while the line is held
function seekTo(event: PointerEvent): void { // move the song to where the mouse is
  const r = frame.contentDocument?.querySelector(".mt-line")?.getBoundingClientRect(); // the line
  if (r?.width) (frame.contentWindow as Island).islandSeek?.((point(event).x - r.left) / r.width); // share of its length
}
screen.addEventListener("pointerdown", (event) => { // the mouse goes down on the box
  if (event.button !== 0 || !lineAt(event)) return; // not on the line
  event.preventDefault(); // no text selection
  seeking = true; // held
  screen.setPointerCapture(event.pointerId); // keep hearing the mouse outside the box
  live.busy = true; // the page must not rebuild now
  seekTo(event); // jump there at once
});
screen.addEventListener("pointermove", (event) => { // every mouse move
  if (seeking) seekTo(event); // the song follows the mouse
});
screen.addEventListener("lostpointercapture", () => { // let go
  if (!seeking) return; // it was something else
  seeking = false; // not held
  live.busy = false; // the page may rebuild again
});

// THE MUSIC TAB'S BUTTONS AND LYRIC LINES: a click on one in the preview is passed on to it.
function buttonAt(event: PointerEvent | MouseEvent): HTMLElement | undefined { // the button under the mouse, if any
  if (page !== "music" || frame.contentDocument?.querySelector<HTMLElement>("#notch")?.dataset.mode !== "open") return undefined; // only the open Music tab
  const { x, y } = point(event as PointerEvent); // where the mouse is
  return frame.contentDocument.elementFromPoint(x, y)?.closest<HTMLElement>(".music-tab button, .music-tab .mt-lyrics p") ?? undefined; // nothing else can be pressed
}
screen.addEventListener("click", (event) => buttonAt(event)?.click()); // press it

// THE COVER THAT LEANS TOWARD THE MOUSE: the preview hears no mouse itself, so the box passes every move on to the Music tab (the tab decides, with its own setting).
function tellTab(type: string, event: PointerEvent): void { // send one mouse message into the preview
  const tab = frame.contentDocument?.querySelector(".music-tab"); // the Music tab, once it exists
  if (page !== "music" || !tab) return; // only the Music page
  const { x, y } = point(event); // where the mouse is, in the preview's own pixels
  tab.dispatchEvent(new PointerEvent(type, { clientX: x, clientY: y })); // the same message a real mouse would send
}
screen.addEventListener("pointermove", (event) => tellTab("pointermove", event)); // the mouse moved over the box
screen.addEventListener("pointerleave", (event) => tellTab("pointerleave", event)); // it left: the cover lies flat again

function partAt(event: PointerEvent): Part | undefined { // the pill part under the mouse, if any
  if (seeking || frame.contentDocument?.querySelector<HTMLElement>("#notch")?.dataset.mode === "open") return undefined; // open island: the pill parts are unseen there, so they cannot be clicked
  const { x, y } = point(event); // where the mouse is
  return EDITS[page]?.find((part) => { // the first part of this page that holds that spot
    const r = frame.contentDocument?.querySelector(part.find)?.getBoundingClientRect(); // where it is drawn
    return !!r && r.width > 0 && x >= r.left - 4 && x <= r.right + 4 && y >= r.top - 6 && y <= r.bottom + 6; // a removed part has no size; a little room around small ones
  });
}
function placeAt(event: PointerEvent): string { // which place the mouse points at
  const r = frame.contentDocument!.querySelector("#notch")!.getBoundingClientRect(); // the pill
  const { x, y } = point(event); // where the mouse is
  if (y > r.bottom + 12) return "off"; // below the pill: remove
  const side = x - (r.left + r.width / 2); // how far from the middle of the pill
  return side < -30 ? "left" : side > 30 ? "right" : "middle"; // left of, right of, or on the middle
}
function nextStyle(id: string): void { // the next option of a style setting, round and round
  const options = SETTINGS.find((setting) => setting.id === id)?.options ?? []; // its options
  if (options.length < 2) return; // nothing to switch between
  const at = options.findIndex((option) => option.value === String(getSetting(id))); // the current one
  setSetting(id, options[(at + 1) % options.length].value); // the one after it
}
let taken: { part: Part; x: number; y: number; moved: boolean } | undefined; // the part being held
screen.addEventListener("pointerdown", (event) => { // the mouse goes down on the box
  const part = partAt(event); // on a part?
  if (!part || event.button !== 0) return; // no, or not the left button
  event.preventDefault(); // no text selection
  taken = { part, x: event.clientX, y: event.clientY, moved: false }; // remember it
  screen.setPointerCapture(event.pointerId); // keep hearing the mouse outside the box
  live.busy = true; // the page must not rebuild now
});
screen.addEventListener("pointermove", (event) => { // every mouse move
  if (!EDITS[page]) return; // the other pages have their own
  screen.style.cursor = taken || seeking ? "grabbing" : partAt(event) ? "grab" : lineAt(event) || buttonAt(event) ? "pointer" : ""; // show that a part can be taken
  if (!taken) return; // nothing held
  if (Math.hypot(event.clientX - taken.x, event.clientY - taken.y) > 4) taken.moved = true; // a real drag, not a click
  if (!taken.moved) return; // still a click
  const place = placeAt(event); // where it is wanted
  if (String(getSetting(taken.part.place)) !== place) setSetting(taken.part.place, place); // the real pill rearranges at once
});
screen.addEventListener("pointerup", () => { // released
  if (!taken || taken.moved) return; // not a click
  live.busy = false; // let go first, so the page redraws and its style box shows the new value
  nextStyle(taken.part.style); // a click: next style
});
screen.addEventListener("lostpointercapture", () => { // the hold is over
  taken = undefined; // forget the part
  live.busy = false; // the page may rebuild again
});

const spare = document.createElement("div"); // under the box: the removed parts, to add them back
spare.className = "chips"; // looks like the scene buttons
stage.append(spare); // into the stage
let spareShown = ""; // what the row shows now
function fillSpare(): void { // redraw the row only when it changes
  const off = EDITS[page]?.filter((part) => getSetting(part.place) === "off") ?? []; // the removed parts
  const now = EDITS[page] ? page + " " + off.map((part) => part.label).join() : ""; // what it should show
  if (now === spareShown) return; // no change
  spareShown = now; // remember it
  spare.hidden = !now; // only on the Idle and Music pages
  const hint = document.createElement("small"); // how to use the pill
  hint.textContent = "Drag a part to move it, drag it below the pill to remove it, click it for the next style." + (page === "music" ? " On the Music tab, drag the time line or press the buttons." : ""); // the words
  spare.replaceChildren(hint, ...off.map((part) => { // one button per removed part
    const button = document.createElement("button"); // the button
    button.type = "button"; // a plain one
    button.textContent = "+ " + part.label; // its name
    button.addEventListener("click", () => { // put it back
      const usual = String(SETTINGS.find((setting) => setting.id === part.place)?.default); // its normal place
      setSetting(part.place, usual === "off" ? "middle" : usual); // back there, or in the middle
    });
    return button; // hand it to the row
  }));
}
window.setInterval(fillSpare, 60); // follow the settings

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
  window.setTimeout(() => (frame.style.opacity = "1"), 750); // show it once the first scene has settled
  if (names.length > 1 && !EDITS[page]) tour = window.setInterval(() => play((at = (at + 1) % names.length)), 3800);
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
