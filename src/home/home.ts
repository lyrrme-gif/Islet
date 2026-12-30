// home.ts: the Home tab. It is a FREE board of widget tiles: there is no grid. Every widget has its own place (x, y) and its own size (w, h) in pixels, so it can sit anywhere and be any size (layout.ts holds the numbers and saves them). The island grows wider when a widget reaches further right than the normal island, and glides back when it leaves. While a widget is resized its LOOK (small, medium or big) switches to the nearest one by itself (the widget's own CSS reads data-size). Every widget lives in its own file in this folder; a new widget = one new line in WIDGETS below. The look is in home.css.
// EDIT MODE (Droppy style): the "Edit" button (top right) turns it on. Then every tile gets a dashed outline and a red minus, and the SHELF takes the place of the dock under the island: one round icon per widget (a blue check on the ones already on Home), a round X (throw the changes away) and a round check (save). Tapping a shelf icon puts that widget at the right end and the island glides wider. A tile can be dragged ANYWHERE, and resized by its right edge, its bottom edge or its bottom-right corner. Widgets NEVER lie on top of each other: when a tile is dragged or resized onto others, those others are pushed sideways (left or right, see pushApart in layout.ts) and glide back when the tile moves away again during the same drag. NOTHING is saved until the check is pressed.

// Bring in the Tab type (what a tab must have) from the tab system.
import type { Tab } from "../tabs/tabs";
// Bring in the Widget type (what a widget must have) from the widget file.
import type { Widget } from "./widgets";
import type { SizeId } from "./widgets";
// Bring in the widgets.
import { clockWidget, classicClockWidget } from "./clock";
import { dateWidget } from "./date";
import { musicWidget } from "./musicwidget";
// Bring in the To-do widget (its list is the same one the To-do tab shows).
import { todoWidget } from "./todowidget";
// Bring in the Weather widget (a widget only, there is no Weather tab).
import { weatherWidget } from "./weather";
// The Shazam widget (listens to the PC's sound and finds the song).
import { shazamWidget } from "./shazamwidget";
// The Timer widget (the same timer as the Timer tab) and the Record widget (remote control of OBS, like the Record tab).
import { timerWidget } from "./focus";
// The Battery widget.
import { todayWidget } from "./scenes"; // the sun-and-hill widgets
import { cpuWidget, ramWidget, batteryWidget, diskWidget, networkWidget } from "./gauges"; // the system widgets
import { recordWidget } from "./recordwidget";
// Bring in the layout tools: the gap, the column counts, the "fit inside" rule, the natural size of a widget, the size limits of a widget, loading, the look chooser, the overlap check, the sideways pushing (one widget, and a whole layout), saving, the used-width count, and the types.
import { GAP, MAX_COLS, MIN_COLS, fit, footprint, limitsFor, loadLayout, lookFor, overlaps, pushApart, saveLayout, separateAll, usedWidth, type Limits, type Metrics, type Placement } from "./layout";
// Bring in the island state (which tab is chosen), the function that makes the open island wider, and the settings reader.
import { state } from "../state";
import { setOpenExtraWidth } from "../notch";
import { INTRO_WORD } from "../popups/introWord"; // the hand-written name, shown while Home has no widgets
// Bring in the tab switch (a click on a widget opens its tab).
import { setTab } from "../tabs/tabs";
// The widget gallery, and the way to make the open island taller for it.
import { drawGallery, stopPreviews, type GalleryHost } from "./gallery";
import { setOpenExtraHeight } from "../notch";
// Bring in the reader of one saved setting.
import { getSetting } from "../settingsStore";
// The fixed size of the open island.
import { OPEN_SIZE } from "../settings";

// Every widget that exists, in the order they are shown on the shelf.
// The newest features' widgets, and the tidy-up after a drag.
import { pcWidget, speedWidget, listenWidget, memoryWidget } from "./aiwidgets";
import { tidy } from "./tidy";
import { modeButton, paintMode } from "./modes"; // dark / light per widget
import { SIZE_IDS as SIZES } from "./widgets"; // small, medium, big
// The widgets that go with the newest island cards.
import { appsWidget, prayerWidget } from "./islandwidgets";
import { nextWidget } from "./morewidgets"; // Next up, Disk, Today
import { monthDotsWidget } from "./monthdots"; // Month dots
import { flipClockWidget } from "./flipclock"; // the two-card clock
import { windWidget, cityNowWidget, hoursWidget } from "./weathertiles"; // small weather tiles
import { sayWidget, quoteWidget, photoWidget } from "./fun"; // sentence, quote, photo
import { petWidget, dogWidget } from "./pets"; // the pixel cat and dog
import { arrange } from "./arrange"; // places all widgets by itself (the arrange button, and the rescue for piled tiles)
const WIDGETS: Widget[] = [clockWidget, classicClockWidget, dateWidget, musicWidget, todoWidget, weatherWidget, shazamWidget, timerWidget, recordWidget, batteryWidget, pcWidget, speedWidget, listenWidget, memoryWidget, prayerWidget, networkWidget, appsWidget, nextWidget, diskWidget, todayWidget, monthDotsWidget, sayWidget, quoteWidget, photoWidget, petWidget, dogWidget, cpuWidget, ramWidget, flipClockWidget, windWidget, cityNowWidget, hoursWidget];

// The space the tab page leaves left and right of the widget area, in pixels (22 on each side, see tabs.css).
const SIDE_PADDING = 44;
// The space the tab page leaves above and below the widget area, in pixels (30 on top and 16 at the bottom, see home.css).
const STAGE_VERTICAL = 36; // 18 on top + 18 below (home.css)

// The small red circle with a white minus (the remove button on a tile in edit mode). Drawn as SVG, so its edge is smooth.
const MINUS_ICON = `<svg viewBox="0 0 18 18" aria-hidden="true"><circle cx="9" cy="9" r="9" fill="#ff453a"/><path d="M5 9h8" stroke="#fff" stroke-width="2" stroke-linecap="round"/></svg>`;
// The small white X (cancel button on the shelf) and the small white check (save button on the shelf), also SVG.
const CANCEL_ICON = `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M6 6l8 8M14 6l-8 8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>`;
const SAVE_ICON = `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M5 10.5l3.4 3.4L15 7" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
// Four rounded squares (the arrange button on the shelf), also SVG.
const ARRANGE_ICON = `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M4 4h4.5v4.5H4zM11.5 4H16v4.5h-4.5zM4 11.5h4.5V16H4zM11.5 11.5H16V16h-4.5z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></svg>`;

// ---- State ----
// The boxes of the widgets. A widget is built ONE time, when it is first placed, and the box is kept (so removing and adding a widget again never builds it twice).
const boxes = new Map<string, HTMLElement>();
// Where each widget sits now and how big it is (filled in build()). The LAST one in the list is drawn on top.
let layout: Placement[] = [];
// The layout as it was when edit mode started (null = not editing). The X button and leaving Home put this back; the check button saves the new layout instead.
let snapshot: Placement[] | null = null;
// True while the Home tab is on screen (the island is open AND Home is chosen).
let homeOn = false;
// True while edit mode is on (dashed outlines, drag, resize, red minus, the shelf in the dock's place).
let editing = false;

// ---- The page parts (found once, in build()) ----
// The whole page (tabs.ts adds the class "tab-view" to it). It carries data-attributes that home.css reads.
let page: HTMLElement;
// The layer that holds the tiles (it covers the whole widget area).
let grid: HTMLElement;
// The Edit button at the top right (it hides while editing, because the shelf has the X and the check then).
let editButton: HTMLElement;
// The shelf: a box that is put INTO the dock the first time edit mode starts (null until then). The dock's glass, its place under the island and its click-through already work, so the shelf only has to fill it.
let shelf: HTMLElement | null = null;

// Find one element inside the page by its CSS selector. If it is missing the page was built wrong, so say so clearly.
function find<T extends Element>(selector: string): T {
  // Ask the page for it.
  const element = page.querySelector<T>(selector);
  // Not there: a mistake in the page text, stop with a clear message.
  if (!element) throw new Error(`home.ts: ${selector} is missing in the page`);
  // Give it back.
  return element;
}

// Give the box of a widget, building it first if this is the first time.
function boxFor(widget: Widget): HTMLElement {
  // Already built: use it.
  const old = boxes.get(widget.id);
  if (old) return old;
  // Not yet: build it and keep it.
  const box = widget.build();
  boxes.set(widget.id, box);
  return box;
}

// Find a widget by its id (undefined when there is none).
function widgetById(id: string): Widget | undefined {
  // Look in the list of all widgets.
  return WIDGETS.find((w) => w.id === id);
}

// The size limits (in pixels) of the widget with this id, for the island size as it is now. undefined when there is no such widget (then fit() uses the global limits).
function limitsOf(id: string): Limits | undefined {
  // The widget, if it exists.
  const widget = widgetById(id);
  // Its limits, or nothing.
  return widget ? limitsFor(widget, metrics()) : undefined;
}

// The numbers the layout tools need, worked out from the island size settings (NOT measured on screen, because the island is gliding while it opens and a measure then would be wrong). One reference cell is a quarter of the normal width and half of the normal height; the limits are the widest Home may become and the height of the widget area.
function metrics(): Metrics {
  // The width of one reference column at the normal island size: the open width, minus the page padding and the three gaps, divided by the four columns.
  const cellW = (OPEN_SIZE.width - SIDE_PADDING - (MIN_COLS - 1) * GAP) / MIN_COLS;
  // The height of the widget area, and from it the height of one of the two reference rows.
  const maxH = OPEN_SIZE.height - STAGE_VERTICAL;
  const cellH = (maxH - GAP) / 2;
  // The widest area: MAX_COLS columns with their gaps. Whole pixels.
  // Never wider than the screen (the screen, not the window: at start the window is still small). 120 px are left for the island's padding, shoulders and a margin.
  const widest = Math.round(MAX_COLS * cellW + (MAX_COLS - 1) * GAP);
  return { cellW, cellH, maxW: Math.min(widest, window.screen.availWidth - 120), maxH: Math.round(maxH) };
}

// Did Home make the island wider? Only then may Home make it narrow again (see applyWidth).
let grewIsland = false;
// While a tile is dragged or resized the island keeps ONE width (this many pixels of widget area). null = follow the tiles. Without it the width and the dragged tile chase each other: a wider island moves the tiles, which changes the width again, and everything jumps.
let heldWidth: number | null = null;
// Hold the island wide enough for the tiles plus some room to move into (never past the widest Home).
function holdWidth(room: number): void {
  heldWidth = Math.min(metrics().maxW, Math.max(OPEN_SIZE.width - SIDE_PADDING, usedWidth(layout) + room)); // never narrower than the normal island
  applyWidth(); // the island glides there once
}

// The right edge of the "+" tile (0 when there is none), so the island is wide enough to show it.
function plusRight(): number {
  const free = editing ? plusPlace() : null;
  return free ? free.x + free.w : 0;
}

// Make the island as wide as the widgets need: the widest right edge of any widget, minus the width the normal island already has. Only the Home tab being CHOSEN counts (not "on screen"), so the island already has the right width when it opens; any other tab chosen = back to the normal width.
function applyWidth(): void {
  // The gallery is open: its width stays.
  if (gallery) return;
  // The width of the widget area at the normal island size.
  const base = OPEN_SIZE.width - SIDE_PADDING;
  // The extra width, in whole pixels (so the island's edge never lands between two screen dots). Never negative.
  const extra = state.tab === "home" ? Math.max(0, Math.round((heldWidth ?? Math.max(usedWidth(layout), plusRight())) - base)) : 0;
  // Home needs no extra width and never asked for any: leave the width alone. Another tab may have set it (the Music lyrics), and this function also runs while Home is hidden.
  if (extra === 0 && !grewIsland) return;
  // Remember whether the extra width on the island is Home's own.
  grewIsland = extra > 0;
  // Ask the island for this extra width (it glides there).
  setOpenExtraWidth(extra);
}

// Put a tile where its placement says (left, top, width, height) and give it and its widget box the look that fits its size (small, medium or big).
function positionTile(tile: HTMLElement, place: Placement, widget: Widget): void {
  // The place and size in pixels.
  tile.style.left = `${place.x}px`;
  tile.style.top = `${place.y}px`;
  tile.style.width = `${place.w}px`;
  tile.style.height = `${place.h}px`;
  // The look that is nearest to this size. It goes on the tile and on the widget's box (the widget's CSS reads it from its own box).
  const look = lookFor(widget, place.w, place.h, metrics());
  tile.dataset.size = look;
  boxFor(widget).dataset.size = look;
  paintMode(widget.id, boxFor(widget)); // dark or light
}

// Take the positions and sizes of a trial layout (made while dragging or resizing) over into the real layout, and move every tile to its new place. The real placement objects are kept (the drag code holds them), only their numbers change.
function applyPlacements(trial: Placement[]): void {
  for (const t of trial) {
    // The real placement and its widget.
    const place = layout.find((p) => p.id === t.id);
    const widget = widgetById(t.id);
    if (!place || !widget) continue;
    // Copy the numbers.
    place.x = t.x;
    place.y = t.y;
    place.w = t.w;
    place.h = t.h;
    // The tile that shows this widget (it is in the tile layer), moved to the new place.
    const tile = grid.querySelector<HTMLElement>(`[data-widget="${t.id}"]`);
    if (tile) positionTile(tile, place, widget);
  }
}

// Put a widget on Home. Sizes are tried in this order: its NORMAL (medium) size where it is free, then its SMALLEST size where that is free, then the normal size with the others pushed sideways, then the smallest size with the others pushed sideways. "at" (optional) is a point on the widget area, used when the widget is dropped there by hand: the widget is centred on that point. Without "at" the free spot is searched: right behind the rightmost widget first (the island glides wider), then anywhere (first free place from the top-left). Gives back the new placement, or null when there is no room at all. Nothing is saved here (the check button saves).
function addWidget(widget: Widget, at?: { x: number; y: number }, wanted: SizeId = "medium"): Placement | null {
  // Already on Home: nothing to add.
  if (layout.some((p) => p.id === widget.id)) return null;
  // The limits, and the two sizes to try: the normal one and the smallest the widget allows.
  const m = metrics();
  const lim = limitsFor(widget, m);
  const sizes = [footprint(widget, wanted, m), { w: lim.minW, h: lim.minH }];
  // A new placement of this widget in one of those sizes, kept inside the limits.
  const make = (size: { w: number; h: number }): Placement => {
    const place: Placement = { id: widget.id, x: 0, y: 0, w: size.w, h: size.h };
    fit(place, m, lim);
    return place;
  };
  // Is the box free of every placed widget?
  const isFree = (place: Placement): boolean => !layout.some((other) => overlaps(place, other));
  // Where "right behind the rightmost widget, centred up-down" is for a placement of this size.
  const rightEnd = usedWidth(layout);
  const x0 = rightEnd > 0 ? rightEnd + GAP : 0;
  // Look for a free spot for this placement and move it there. With "at": only the dropped point. Without: right end first, then the first free place (10 pixel steps).
  const freeSpot = (place: Placement): boolean => {
    if (at) {
      place.x = at.x - place.w / 2;
      place.y = at.y - place.h / 2;
      fit(place, m, lim);
      return isFree(place);
    }
    const y0 = Math.round((m.maxH - place.h) / 2);
    if (x0 + place.w <= m.maxW && isFree({ ...place, x: x0, y: y0 })) {
      place.x = x0;
      place.y = y0;
      return true;
    }
    for (let y = 0; y <= m.maxH - place.h; y += 10) {
      for (let x = 0; x <= m.maxW - place.w; x += 10) {
        if (isFree({ ...place, x, y })) {
          place.x = x;
          place.y = y;
          return true;
        }
      }
    }
    return false;
  };
  // 1 and 2: a free spot, normal size first, then the smallest size.
  for (const size of sizes) {
    const place = make(size);
    if (freeSpot(place)) {
      layout.push(place);
      render();
      return place;
    }
  }
  // 3 and 4: no free spot, so push the others sideways (at the dropped point, or at the right end), normal size first, then the smallest size.
  for (const size of sizes) {
    const place = make(size);
    if (at) {
      place.x = at.x - place.w / 2;
      place.y = at.y - place.h / 2;
    } else {
      place.x = x0;
      place.y = Math.round((m.maxH - place.h) / 2);
    }
    fit(place, m, lim);
    layout.push(place);
    if (pushApart(layout, place.id, m)) {
      render();
      return place;
    }
    // No room that way: take it out again.
    layout.pop();
  }
  // A drop point that did not work: try again without it (right end, or any free place).
  if (at) return addWidget(widget, undefined, wanted);
  // No room at all.
  return null;
}

// Remove the widget with this id from Home (its box is kept, in case it is added again). Not saved until the check.
function removeWidget(id: string): void {
  // Keep every placement except this one.
  layout = layout.filter((p) => p.id !== id);
  // Draw again (render also tells the widget it is no longer on screen, and the island may get narrower).
  render();
}

// The layouts already offered since editing started, and how many times the arrange button was pressed.
const offered = new Set<string>();
let turn = 0;
// A layout written as one short text, so two layouts can be compared.
function signature(list: Placement[]): string {
  return list.map((p) => `${p.id}:${p.x},${p.y},${p.w},${p.h}`).sort().join(";");
}
// The arrange button: show a layout that has not been offered yet. The first press keeps your order; later presses also mix the order. Nothing is saved (the check does that).
function suggest(): void {
  const m = metrics();
  offered.add(signature(layout)); // what is on screen now does not count as new
  for (let attempt = 0; attempt < 80; attempt++) {
    const order = turn === 0 ? undefined : layout.map((p) => ({ id: p.id, key: Math.random() })).sort((a, b) => a.key - b.key).map((p) => p.id); // a shuffled order
    const trial = layout.map((p) => ({ ...p })); // try on copies
    const ok = arrange(trial, WIDGETS, m, turn++, order); // the next style
    if (!ok) continue;
    for (const p of trial) fit(p, m, limitsOf(p.id)); // the same rule render() applies
    if (offered.has(signature(trial))) continue; // seen before: try another
    layout = trial;
    offered.add(signature(layout));
    render();
    return;
  }
  offered.clear(); // every possibility was shown: start over at the next press
}

// Start edit mode: remember the layout as it is now (a copy, so later changes cannot touch it).
function startEditing(): void {
  // Copy every placement.
  snapshot = layout.map((p) => ({ ...p }));
  editing = true;
  offered.clear(); // a new editing session starts with fresh suggestions
  turn = 0;
  render();
}

// End edit mode. With save = true the new layout is kept (and stored); with save = false the old layout comes back.
function stopEditing(save: boolean): void {
  // Not editing: nothing to end.
  if (!editing) return;
  closeGallery();
  // Save the new layout, or go back to the copy made at the start.
  if (save) saveLayout(layout);
  else if (snapshot) layout = snapshot;
  // Edit mode is over; the copy is not needed any more.
  snapshot = null;
  editing = false;
  render();
}

// Bring a tile to the front: its placement goes to the end of the list (so it stays in front after the next draw) and its box goes to the end of the layer (so it is in front right now).
function bringToFront(place: Placement, tile: HTMLElement): void {
  // Same list without this placement, then this placement at the end.
  layout = layout.filter((p) => p !== place);
  layout.push(place);
  // Moving a box to the end of its parent puts it on top of its brothers.
  grid.appendChild(tile);
}

// Start dragging a tile. The tile follows the pointer exactly, wherever it goes (kept inside the widest area). The island glides wider while the tile is pushed to the right. Nothing is saved here (the check button saves).
function startDrag(down: PointerEvent, place: Placement, widget: Widget, tile: HTMLElement, grab?: { x: number; y: number }, leave?: { outside: (x: number, y: number) => boolean; onLeave: () => void }): void {
  // Only the main (left) button drags.
  if (down.button !== 0) return;
  // Do not let the press start a text selection.
  down.preventDefault();
  // The limits of the widget area.
  const m = metrics();
  // This widget's own size limits (a drag keeps the size, but fit() still wants them).
  const lim = limitsFor(widget, m);
  // Where the pointer holds the tile: the distance from the tile's top-left corner to the pointer. It is measured on the SCREEN against the widget area as it is right now. A tile dragged from the shelf passes its own grab point (its middle).
  const area = grid.getBoundingClientRect();
  const grabX = grab ? grab.x : down.clientX - (area.left + place.x);
  const grabY = grab ? grab.y : down.clientY - (area.top + place.y);
  // The last place of the pointer (it is moved by the pointer, and read again every frame while the island glides).
  let lastX = down.clientX;
  let lastY = down.clientY;
  // The frame loop that keeps the tile under the pointer even when the pointer stands still but the island glides wider (the widget area moves on the screen then).
  let frame = 0;
  // The touched tile comes to the front and looks "lifted" (home.css).
  bringToFront(place, tile);
  tile.classList.add("dragging");
  // Where EVERY widget was when the drag started. Each move is worked out from this (not from the last move), so the widgets that were pushed aside glide back when the tile leaves them.
  const base = layout.map((p) => ({ ...p }));
  // Put the tile under the pointer (at the last pointer place), kept inside the area; every widget it covers is pushed sideways; the island width follows.
  const follow = (): void => {
    // A drag that came from the shelf: when the pointer has left the widget area, the drag is over and the caller takes the widget off Home again (it turns back into a ghost under the pointer).
    if (leave && leave.outside(lastX, lastY)) {
      onEnd();
      leave.onLeave();
      return;
    }
    // A fresh copy of the start layout, with the dragged tile at its new spot.
    const trial = base.map((p) => ({ ...p }));
    const me = trial.find((p) => p.id === place.id);
    if (!me) return;
    // The widget area's place on the screen NOW (it moves when the island glides wider), so the tile stays under the pointer.
    const now = grid.getBoundingClientRect();
    me.x = lastX - now.left - grabX;
    me.y = lastY - now.top - grabY;
    const room = { ...m, maxW: heldWidth ?? m.maxW }; // tiles stay inside the width the island is holding, so none is cut off
    fit(me, room, lim);
    // Push the others away. When that is not possible (no room), the tile simply stays at its last good spot.
    if (!pushApart(trial, place.id, room)) return;
    // Show it.
    applyPlacements(trial);
    applyWidth();
  };
  // The pointer moved: remember where it is and place the tile.
  const onMove = (move: PointerEvent): void => {
    // The release was missed (it happened outside the window).
    if (move.buttons === 0) return onEnd();
    lastX = move.clientX;
    lastY = move.clientY;
    if (heldWidth === null && Math.hypot(lastX - down.clientX, lastY - down.clientY) > 3) holdWidth(place.w + GAP); // room for one more tile of this size
    follow();
  };
  // Every frame while the drag lasts, place the tile again (only matters while the island glides and the pointer stands still).
  // True once the drag has ended (the frame loop must not start again after it ended itself).
  let ended = false;
  const loop = (): void => {
    follow();
    if (!ended) frame = requestAnimationFrame(loop);
  };
  frame = requestAnimationFrame(loop);
  // The pointer is released or the press is cancelled: stop listening and drop the "lifted" look.
  const onEnd = (): void => {
    ended = true;
    cancelAnimationFrame(frame);
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onEnd);
    window.removeEventListener("pointercancel", onEnd);
    window.removeEventListener("blur", onEnd);
    tile.classList.remove("dragging");
    heldWidth = null; // let go: the island fits the tiles again
    settle();
    applyWidth();
  };
  window.addEventListener("blur", onEnd);
  // The listeners sit on the window, so they live on while the pointer leaves the tile.
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onEnd);
  window.addEventListener("pointercancel", onEnd);
}

// After a drag or resize: line everything up (only while editing and while the tile is still on Home).
function settle(): void {
  if (!editing) return;
  const m = metrics();
  const trial = layout.map((p) => ({ ...p }));
  tidy(trial, m.maxW, m.maxH);
  for (const p of trial) fit(p, m, limitsOf(p.id));
  applyPlacements(trial);
  applyWidth();
}

// Start resizing a tile by one of its edges. axis "x" = the right edge (width only), "y" = the bottom edge (height only), "xy" = the bottom-right corner (both). The size follows the pointer exactly (in whole pixels), not smaller than the minimum and not past the edge of the widest area. While it changes, the widget switches its look to the nearest one, and the island grows or shrinks with it. Nothing is saved here (the check button saves).
function startResize(down: PointerEvent, place: Placement, widget: Widget, tile: HTMLElement, axis: "x" | "y" | "xy"): void {
  // Only the main (left) button resizes.
  if (down.button !== 0) return;
  // Do not let the press start a text selection or a tile drag.
  down.preventDefault();
  // The limits, the size the tile had and where the pointer was when it was pressed.
  const m = metrics();
  // This widget's own smallest and biggest size.
  const lim = limitsFor(widget, m);
  const startW = place.w;
  const startH = place.h;
  const pointerX = down.clientX;
  const pointerY = down.clientY;
  // The touched tile comes to the front.
  bringToFront(place, tile);
  // Where EVERY widget was when the resize started (each move is worked out from this, so pushed widgets glide back when the tile gets smaller again).
  const base = layout.map((p) => ({ ...p }));
  const startSize = SIZES.indexOf(lookFor(widget, startW, startH, m)); // 0 small, 1 medium, 2 big
  // While the pointer moves: the new width and / or height, kept between the minimum and the room that is left to the edge of the area. The widgets it now covers are pushed sideways; when that is not possible (no room) the size stays at its last good value.
  const onMove = (move: PointerEvent): void => {
    if (move.buttons === 0) return onEnd();
    if (heldWidth === null && Math.hypot(move.clientX - pointerX, move.clientY - pointerY) > 3) holdWidth(lim.maxW - startW); // room to grow into
    // A fresh copy of the start layout, with the tile at its new size.
    const trial = base.map((p) => ({ ...p }));
    const me = trial.find((p) => p.id === place.id);
    if (!me) return;
    // A short pull (15 pixels) jumps to the next fixed size, every further 90 pixels one more.
    const travel = (axis === "y" ? 0 : move.clientX - pointerX) + (axis === "x" ? 0 : move.clientY - pointerY);
    const steps = Math.abs(travel) < 15 ? 0 : Math.sign(travel) * Math.ceil((Math.abs(travel) - 14) / 90);
    Object.assign(me, footprint(widget, SIZES[Math.max(0, Math.min(2, startSize + steps))], m));
    if (me.y + me.h > m.maxH) me.y = m.maxH - me.h; // no room below: it grows upwards
    // Keep the whole box inside the area.
    const room = { ...m, maxW: heldWidth ?? m.maxW }; // tiles stay inside the width the island is holding, so none is cut off
    fit(me, room);
    if (!pushApart(trial, place.id, room)) return;
    // Show it (the look switch and the island width follow).
    applyPlacements(trial);
    applyWidth();
  };
  // The pointer is released or the press is cancelled: stop listening.
  const onEnd = (): void => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onEnd);
    window.removeEventListener("pointercancel", onEnd);
    window.removeEventListener("blur", onEnd);
    heldWidth = null; // let go: the island fits the tiles again
    settle();
    applyWidth();
  };
  window.addEventListener("blur", onEnd);
  // The listeners sit on the window, so they live on while the pointer is outside the tile.
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onEnd);
  window.addEventListener("pointercancel", onEnd);
}

// Put the shelf into the dock (the first time it is needed) and fill it: one round icon per widget, then the X and the check.
function renderShelf(): void {
  // Not editing: nothing to draw (home.css hides the shelf and shows the dock again).
  if (!editing) return;
  // First time: make the shelf box and put it into the dock. A press on the shelf must not reach the dock's own press code (it would start the glass lens), so pointerdown stops here.
  if (!shelf) {
    const dock = document.getElementById("dock");
    // No dock in this page (should not happen): nothing to do.
    if (!dock) return;
    shelf = document.createElement("div");
    shelf.id = "home-shelf";
    shelf.addEventListener("pointerdown", (e) => e.stopPropagation());
    // One listener for all shelf buttons: it looks at which button was pressed.
    shelf.addEventListener("click", onShelfClick);
    dock.appendChild(shelf);
  }
  // The shelf: the icons (they scroll sideways when there are many), then the X and the check.
  shelf.innerHTML = `<div class="shelf-items"><button type="button" class="shelf-add" data-act="gallery">+ Add widget</button></div><div class="shelf-end"><button type="button" class="shelf-round" data-act="arrange" title="Suggest a layout" aria-label="Suggest another layout">${ARRANGE_ICON}</button><button type="button" class="shelf-round" data-act="cancel" aria-label="Cancel and throw the changes away">${CANCEL_ICON}</button><button type="button" class="shelf-round" data-act="save" data-primary="true" aria-label="Save the changes">${SAVE_ICON}</button></div>`;
}

// ---- The widget gallery ----
// How much the open island grows for it, and the widest it gets.
const GALLERY_GROW = 230;
const GALLERY_WIDTH = 760;
// The gallery box while it is open (null = closed).
let gallery: HTMLElement | null = null;

// Open the gallery over the page.
function openGallery(): void {
  if (gallery || !editing) return;
  gallery = document.createElement("div");
  gallery.className = "home-gallery";
  // A click in it must not close the island.
  gallery.setAttribute("data-keep-open", "");
  gallery.addEventListener("click", (e) => e.stopPropagation());
  gallery.addEventListener("pointerdown", (e) => e.stopPropagation());
  page.append(gallery);
  page.dataset.gallery = "on";
  // The island glides bigger.
  grewIsland = true;
  setOpenExtraWidth(Math.max(0, GALLERY_WIDTH - OPEN_SIZE.width, usedWidth(layout) + SIDE_PADDING - OPEN_SIZE.width));
  setOpenExtraHeight(GALLERY_GROW);
  drawGallery(gallery, galleryHost);
}

// Close it, give every widget its box back, and go back to the normal size.
function closeGallery(): void {
  if (!gallery) return;
  stopPreviews();
  gallery.remove();
  gallery = null;
  delete page.dataset.gallery;
  setOpenExtraHeight(0);
  render();
}

// What the gallery asks Home to do.
const galleryHost: GalleryHost = {
  widgets: WIDGETS,
  isPlaced: (id) => layout.some((p) => p.id === id),
  liveBox: (widget) => boxFor(widget),
  tileBox: (id) => (layout.some((p) => p.id === id) ? (boxes.get(id) ?? null) : null),
  size: (widget, size) => footprint(widget, size, metrics()),
  add: (widget, size) => addWidget(widget, undefined, size) !== null,
  close: () => closeGallery(),
};

// A free place for the "+" tile (one small cell), or null when Home is full.
function plusPlace(): { x: number; y: number; w: number; h: number } | null {
  const m = metrics();
  const w = Math.round(m.cellW);
  const h = Math.round(m.cellH);
  // Inside the width Home has now, or just right of the last tile.
  const right = Math.min(m.maxW, Math.max(OPEN_SIZE.width - SIDE_PADDING, usedWidth(layout) + GAP + w));
  for (let y = 0; y <= m.maxH - h; y += 10) {
    for (let x = 0; x <= right - w; x += 10) {
      const place = { x, y, w, h };
      if (!layout.some((other) => overlaps(place, other))) return place;
    }
  }
  return null;
}

// A click somewhere on the shelf: the X, the check, or a widget icon.
function onShelfClick(event: Event): void {
  // The button that was pressed (the picture inside can be the click target, so look for the button around it).
  const button = (event.target as Element).closest<HTMLElement>("button");
  if (!button) return;
  // The squares = suggest another layout (not saved yet: the X still brings the old layout back).
  if (button.dataset.act === "arrange") return suggest();
  // X = back to the old layout, check = keep the new one.
  if (button.dataset.act === "cancel") return stopEditing(false);
  if (button.dataset.act === "save") return stopEditing(true);
  // Add widget = the gallery.
  if (button.dataset.act === "gallery") return openGallery();
}

// Make one resize handle (a thin strip on an edge of the tile, or the corner). Pressing it starts a resize on that axis (stopPropagation: the press must not also start a tile drag).
function makeHandle(className: string, axis: "x" | "y" | "xy", place: Placement, widget: Widget, tile: HTMLElement): HTMLElement {
  // The strip, with its class (home.css gives it the cursor and the place).
  const handle = document.createElement("div");
  handle.className = className;
  handle.addEventListener("pointerdown", (e) => {
    e.stopPropagation();
    startResize(e, place, widget, tile, axis);
  });
  return handle;
}

// Draw everything: the tiles, the shelf, and the width of the island. Also tell every widget whether it is on screen now.
function render(): void {
  // The limits. Every placement is put inside them and inside its own widget's size limits (they change when the island size setting changes).
  const m = metrics();
  for (const place of layout) {
    const widget = widgetById(place.id);
    if (widget) Object.assign(place, footprint(widget, lookFor(widget, place.w, place.h, m), m)); // only the three fixed sizes exist
    fit(place, m); // inside the area
  }
  // Nothing may lie on top of another widget: pull apart anything that does (for example after the island size setting changed).
  separateAll(layout, m);
  // Some could not be pulled apart (no room that way): pack them all again, so no tile ever hides another.
  if (layout.some((a, i) => layout.slice(i + 1).some((b) => overlaps(a, b)))) arrange(layout, WIDGETS, m);
  // The island gets the width the widgets need.
  applyWidth();
  // The new tiles, collected here and put into the layer in one go.
  const tiles: HTMLElement[] = [];
  // Walk through the placed widgets (the last one is drawn on top).
  for (const place of layout) {
    // The widget with this id (a widget that no longer exists is skipped).
    const widget = widgetById(place.id);
    if (!widget) continue;
    // The tile.
    const tile = document.createElement("div");
    // Its class, so home.css can style it.
    tile.className = "home-tile";
    // The widget's id as a data-attribute (handy for the CSS and for tests).
    tile.dataset.widget = widget.id;
    // Put the widget's own box into the tile.
    tile.appendChild(boxFor(widget));
    // Its place, its size and the look that fits it (also written on the box, the widget's CSS reads it from there).
    positionTile(tile, place, widget);
    // In edit mode the tile gets a remove button, the resize handles, and can be dragged.
    if (editing) {
      // The red minus button.
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "home-remove";
      remove.setAttribute("aria-label", `Remove ${widget.label}`);
      remove.innerHTML = MINUS_ICON;
      // A click removes the widget. (stopPropagation on pointerdown: the press must not also start a drag.)
      remove.addEventListener("click", () => removeWidget(widget.id));
      remove.addEventListener("pointerdown", (e) => e.stopPropagation());
      tile.appendChild(remove);
      if (widget.id !== "music") tile.appendChild(modeButton(widget.id, boxFor(widget))); // sun / moon (the music card takes its colours from the cover)
      // The three resize handles: the right edge (width), the bottom edge (height) and the corner (both).
      tile.appendChild(makeHandle("home-resize", "x", place, widget, tile));
      tile.appendChild(makeHandle("home-resize-b", "y", place, widget, tile));
      tile.appendChild(makeHandle("home-resize-c", "xy", place, widget, tile));
      // Pressing anywhere else on the tile starts a drag.
      tile.addEventListener("pointerdown", (e) => startDrag(e, place, widget, tile));
    }
    // Collect the tile.
    tiles.push(tile);
  }
  // No widgets at all: home.css shows the name and keeps the Edit button in sight.
  page.toggleAttribute("data-empty", layout.length === 0);
  // Replace everything in the layer with the new tiles.
  // The "+" tile in free space, while editing.
  const free = editing ? plusPlace() : null;
  if (free) {
    const plus = document.createElement("button");
    plus.type = "button";
    plus.className = "home-plus";
    plus.textContent = "+";
    plus.setAttribute("aria-label", "Add widget");
    Object.assign(plus.style, { left: `${free.x}px`, top: `${free.y}px`, width: `${free.w}px`, height: `${free.h}px` });
    plus.addEventListener("click", (e) => { e.stopPropagation(); openGallery(); });
    tiles.push(plus);
  }
  grid.replaceChildren(...tiles);
  // Tell home.css what is going on: the edit look (dashed outlines, red minus, handles) is on while editing.
  page.dataset.edit = editing ? "on" : "off";
  // A click inside the page must not close the island while editing (tabs.ts looks for this attribute).
  page.toggleAttribute("data-keep-open", editing);
  // The Edit button only shows when not editing.
  editButton.hidden = editing;
  // Tell the whole page (home.css and clickthrough.ts read it) whether the shelf has taken the dock's place. Only while Home is really on screen.
  const shelfOn = editing && homeOn;
  const root = document.documentElement;
  // Only touch the page when the value really changes, so the click-through watcher is woken exactly once per change.
  if ((root.dataset.homeEdit === "on") !== shelfOn) {
    root.dataset.homeEdit = shelfOn ? "on" : "off";
    // The dock changed its size and content: tell clickthrough.ts to look at the dock's box again.
    window.dispatchEvent(new Event("notch-reshaped"));
  }
  // The shelf.
  renderShelf();
  // Tell every built widget: on screen (Home is on and it is placed) or not.
  for (const widget of WIDGETS) {
    // A widget that was never built has nothing running, so it is skipped.
    if (!boxes.has(widget.id)) continue;
    // True only when Home is on screen AND this widget has a place.
    widget.setActive?.(homeOn && layout.some((p) => p.id === widget.id));
  }
}

// Is this widget on Home already? (The voice cards ask, to draw their pin button.)
export const isPinned = (id: string): boolean => layout.some((p) => p.id === id);

// Put a widget on Home from outside (the pin button of a voice card) and save at once. false = there is no room.
export function pinWidget(id: string): boolean {
  // Already there: nothing to do.
  if (isPinned(id)) return true;
  // Find the widget and give it a free place.
  const widget = WIDGETS.find((w) => w.id === id);
  if (!widget || !grid || !addWidget(widget)) return false;
  // Keep it for the next start.
  saveLayout(layout);
  return true;
}

// The Home tab: its id, its name, its icon (a house, on a 20 x 20 grid) and the functions that build and run its page.
export const homeTab: Tab = {
  // The name for the code.
  id: "home",
  // The name people read.
  label: "Home",
  // The icon: a house outline. "currentColor" means "use the text colour", so the dock can make it white or blue.
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3.5 9.2 10 3.6l6.5 5.6V16a.9.9 0 0 1-.9.9H12v-4.4H8v4.4H4.4a.9.9 0 0 1-.9-.9z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/></svg>`,
  // Builds the page once, at start.
  build: () => {
    // The page box.
    page = document.createElement("div");
    // Its class, so home.css can style it.
    page.className = "home";
    // The parts: a stage (the widget area; the tile layer lies exactly over it), and the Edit button at the top right.
    page.innerHTML = `
      <div class="home-stage">
        <div class="home-grid"></div>
      </div>
      <div class="home-word">${INTRO_WORD}</div>
      <div class="home-bar">
        <button type="button" class="home-btn" data-act="edit">Edit</button>
      </div>`;
    // Find the parts and remember them.
    grid = find(".home-grid");
    editButton = find('[data-act="edit"]');
    // The Edit button starts edit mode.
    editButton.addEventListener("click", startEditing);
    let hold = 0;
    const release = () => clearTimeout(hold);
    grid.addEventListener("pointerdown", (e) => {
      release();
      if (editing || e.button !== 0 || (e.target as Element).closest("button, input, .ai-tap")) return;
      hold = window.setTimeout(startEditing, 600);
    });
    for (const name of ["pointerup", "pointerleave", "pointercancel"]) grid.addEventListener(name, release);
    // A click on a widget never closes the island. A widget that has its own tab opens it, unless the click was on something inside that does its own job.
    grid.addEventListener("click", (e) => {
      const target = e.target as Element;
      const id = target.closest<HTMLElement>(".home-tile")?.dataset.widget;
      // Beside the widgets: the click closes the island as before.
      if (!id) return;
      e.stopPropagation();
      // Editing, or a button, a field, a time line ... : nothing more to do.
      if (editing || target.closest('button, input, select, textarea, a, [data-keep-open], .ai-tap, .wtm-dial, .wmus[data-size="small"] .wmus-art')) return;
      // These widgets have a tab with the same name (and it is switched on in Settings).
      if (["music", "timer", "todo", "record"].includes(id) && getSetting(`tabOn_${id}`) !== "off") setTab(id);
    });
    window.addEventListener("keydown", (e) => {
      if (e.key !== "Escape" || !editing) return;
      // Escape leaves the gallery first, then edit mode.
      if (gallery) closeGallery();
      else stopEditing(false);
    });
    // Load the saved layout (or the default one) and draw it.
    layout = loadLayout(WIDGETS, metrics());
    // Line up a layout that was saved before the tidy-up existed.
    tidy(layout, metrics().maxW, metrics().maxH);
    render();
    // Give the page back to tabs.ts.
    return page;
  },
  // Called by tabs.ts: true = Home is on screen, false = it is not. When it goes away, edit mode ends and the changes are thrown away (so edit mode never stays on by accident, and a half-done edit is never saved without the check).
  setActive: (on) => {
    // Remember it.
    homeOn = on;
    // Not built yet: nothing to update.
    if (!grid) return;
    // Leaving Home (or closing the island) while editing: back to the saved layout.
    if (!on && editing) {
      closeGallery();
      if (snapshot) layout = snapshot;
      snapshot = null;
      editing = false;
    }
    // Draw again, which also tells the widgets and gives the island the right width (the normal width when another tab is chosen).
    render();
  },
};
