// tabs.ts: the tab system. A tab is one page inside the OPEN island (Clock, Timer, later Home, Music ...). This file keeps the list of tabs, builds the dock (the glass bar of icons under the island), and shows the chosen tab. Each tab lives in its own file and only says what it is (see the Tab type).
//
// The dock works like the iOS "Liquid Glass" tab bar (the user's video, 2026-12-11):
//   - a wide glass capsule with one item per tab (icon + name),
//   - the chosen item is blue and sits on a darker pill that slides to the new item,
//   - when you PRESS the dock a glass LENS lifts out under the cursor, magnifies the items under it and follows the cursor while you hold; when you let go the tab under the lens is chosen and the lens melts away.

// (The look of the tab area and the dock is in src/tabs/tabs.css, loaded by a link in index.html. The real glass drawing of the dock and the lens is in src/glass/glass.ts.)
// Bring in the island's state: it remembers the mode (open / closed ...) and which tab is chosen.
import { state } from "../state";

// What a tab is: a name for the code, a name for people, an icon, a function that builds its page once, and an optional switch that says "you are on screen now" or "you are not".
export type Tab = {
  // A short name for the code, for example "home". It must be different for every tab.
  id: string;
  // The name people read (shown as a tooltip on the dock icon).
  label: string;
  // The icon, as the text of an SVG picture on a 20 x 20 grid.
  icon: string;
  // Builds the page of this tab. It is called once, at start.
  build: () => HTMLElement;
  // Optional. Called with true when this tab is on screen (the island is open AND this tab is chosen) and with false when it is not. A tab uses it to stop its own work (timers, animations) while nobody sees it.
  setActive?: (on: boolean) => void;
};

// How much bigger the lens shows the items under it (1.18 = 18 percent bigger).
const MAGNIFY = 1.18;
// How much wider than one item the lens is (pixels, total), and how far it sticks out above and below the dock (pixels, each side).
const LENS_EXTRA_W = 16;
const LENS_OVER_Y = 5;

// The tabs, in the order of the dock. Filled by initTabs.
let list: Tab[] = [];
// The page of every tab (built once), found by the tab's id.
const views = new Map<string, HTMLElement>();
// The real dock button of every tab, found by the tab's id.
const buttons = new Map<string, HTMLButtonElement>();
// The ids of the tabs that are switched OFF in the settings. Their dock items are hidden and the dock never picks them (see setTabOptions).
const off = new Set<string>();
// The look-alike item of every tab inside the lens (the lens shows these, magnified), found by the tab's id.
const ghosts = new Map<string, HTMLElement>();
// The parts of the dock that the code moves: the dock box, the dark pill behind the chosen item, the lens, and the copy of the item row inside the lens.
let dockEl: HTMLElement | null = null;
let pillEl: HTMLElement | null = null;
let lensEl: HTMLElement | null = null;
let ghostRow: HTMLElement | null = null;
// The row of the REAL items (the lens hides the part of it that is under the lens, so no item is seen twice).
let rowEl: HTMLElement | null = null;

// A spring (the same maths Glisse uses for iOS 26's tab bar): value moves toward goal, with a little overshoot. k = stiffness, c = damping.
type Spring = { v: number; vel: number; goal: number; k: number; c: number };
// Move a spring forward by dt seconds, in small steps so it never blows up.
function stepSpring(s: Spring, dt: number): void {
  // About 4 ms per step.
  const n = Math.max(1, Math.ceil(dt / 0.004));
  const h = dt / n;
  for (let i = 0; i < n; i++) {
    // Pull toward the goal, minus friction.
    const acc = -s.k * (s.v - s.goal) - s.c * s.vel;
    s.vel += acc * h;
    s.v += s.vel * h;
  }
}
// The lens' position (pixels from the dock's left edge) and how far it is out (0 = gone, 1 = fully out). Resting values: Glisse REST = 1024 / 58.9 and 676 / 47.8. While held: DRAG = 2500 / 94 and 576 / 44.2.
const posSpring: Spring = { v: 0, vel: 0, goal: 0, k: 1024, c: 58.9 };
const outSpring: Spring = { v: 0, vel: 0, goal: 0, k: 676, c: 47.8 };
// The mouse is down (the lens is being dragged), the id of the waiting animation frame (0 = the loop is not running), and the time of the last frame.
let holding = false;
let frame = 0;
let last = 0;
// The size of the lens in pixels, measured when the lens comes out.
let lensW = 0;
let lensH = 0;
// Tell every tab whether it is on screen right now. A tab is on screen only when the island is open AND it is the chosen tab.
function syncActive(): void {
  // Is the island open? Only then can anyone see a tab.
  const open = state.mode === "open";
  // Walk through the tabs and tell each one (tabs without a setActive are skipped by the "?.").
  for (const tab of list) if (!(open && tab.id === state.tab)) tab.setActive?.(false);
  // Then the one tab that is on screen.
  if (open) list.find((tab) => tab.id === state.tab)?.setActive?.(true);
}

// Put the dark pill behind the chosen item (it slides there, the CSS gives it the glide).
function placePill(): void {
  // The button of the chosen tab. Without it (or without the pill) there is nothing to place.
  const button = buttons.get(state.tab);
  if (!button || !pillEl) return;
  // The pill is exactly as wide as the item and starts at its left edge.
  pillEl.style.width = `${button.offsetWidth}px`;
  pillEl.style.transform = `translateX(${button.offsetLeft}px)`;
}

// The id of the tab whose item is closest to a position (pixels from the dock's left edge).
function itemAt(x: number): string {
  // Start with the first tab and remember how far its middle is from the position.
  let bestId = list[0].id;
  let bestGap = Infinity;
  // Look at every item and keep the closest one.
  for (const [id, button] of buttons) {
    // A tab that is switched off has no item on screen, so it can never be the closest one.
    if (off.has(id)) continue;
    // The distance from the position to the middle of this item.
    const gap = Math.abs(button.offsetLeft + button.offsetWidth / 2 - x);
    // Closer than the best so far: remember it.
    if (gap < bestGap) {
      bestGap = gap;
      bestId = id;
    }
  }
  // The closest one.
  return bestId;
}

// The middle of an item (pixels from the dock's left edge).
function centerOf(id: string): number {
  // The button of that tab.
  const button = buttons.get(id)!;
  // Its left edge plus half its width.
  return button.offsetLeft + button.offsetWidth / 2;
}

// Draw the lens for the current numbers (position, how far it is out), and light up the right item inside it.
function paintLens(stretch: number): void {
  // Nothing to draw before the dock is built.
  if (!lensEl || !ghostRow || !dockEl) return;
  // The lens grows from 55 percent to 100 percent while it comes out, and is a little stretched sideways when it moves fast (like a drop of liquid).
  const grow = 0.55 + 0.45 * Math.min(1.15, Math.max(0, outSpring.v));
  // Move the lens: its middle goes to posSpring.v, and it sticks out LENS_OVER_Y above the dock.
  lensEl.style.transform = `translate3d(${posSpring.v - lensW / 2}px, ${-LENS_OVER_Y}px, 0) scale(${grow * (1 + stretch)}, ${grow})`;
  // How far the lens is out, as a number the glass drawing (glass.ts) can read.
  lensEl.dataset.k = Math.min(1, Math.max(0, outSpring.v)).toFixed(3);
  // How see-through the lens is: gone at 0, fully there at 1.
  lensEl.style.opacity = String(Math.min(1, Math.max(0, outSpring.v) * 1.6));
  // Magnify the item row inside the lens: the point of the dock under the lens' middle must end up in the lens' middle, 22 percent bigger.
  const cy = dockEl.offsetHeight / 2;
  ghostRow.style.transform = `translate(${lensW / 2 - posSpring.v * MAGNIFY}px, ${lensH / 2 - cy * MAGNIFY}px) scale(${MAGNIFY})`;
  // Hide the real items under the lens (they would show through its glass next to the magnified copy). A mask cuts a gap in the real row at the lens' place, 10 pixels narrower than the lens so the rounded ends of the lens cover the rest. When the lens is gone the mask is removed.
  if (rowEl) {
    // No lens, no mask.
    let mask = "none";
    if (outSpring.v >= 0.02) {
      // Half the width of the gap, and its left and right end measured from the row's own left edge.
      const half = Math.max(0, (lensW / 2) * grow * (1 + stretch) - 10);
      const left = posSpring.v - rowEl.offsetLeft - half;
      const right = posSpring.v - rowEl.offsetLeft + half;
      mask = `linear-gradient(90deg, #000 ${left - 1}px, transparent ${left + 1}px, transparent ${right - 1}px, #000 ${right + 1}px)`;
    }
    rowEl.style.maskImage = mask;
    rowEl.style.webkitMaskImage = mask;
  }
  // While the mouse is held, the item under the lens is lit blue; otherwise the chosen tab is.
  const lit = holding ? itemAt(posSpring.v) : state.tab;
  // Set the blue look on that item and take it off the others.
  for (const [id, ghost] of ghosts) ghost.dataset.active = String(id === lit);
}

// Use the soft "rest" springs or the quick "drag" springs, depending on whether the mouse is held (the numbers are Glisse's).
function tuneSprings(): void {
  // Held: the lens follows the cursor tightly. Not held: it glides to its place with a little overshoot.
  posSpring.k = holding ? 2500 : 1024;
  posSpring.c = holding ? 94 : 58.9;
  outSpring.k = holding ? 576 : 676;
  outSpring.c = holding ? 44.2 : 47.8;
}

// The animation loop of the lens: it moves the two springs every frame and stops by itself when the lens has landed and is gone.
function loop(now: number): void {
  // Seconds since the last frame (at most 50 ms, so a stall never makes a jump).
  const dt = last ? Math.min(0.05, (now - last) / 1000) : 0.016;
  // Remember this frame's time.
  last = now;
  // Move both springs.
  stepSpring(posSpring, dt);
  stepSpring(outSpring, dt);
  // The stretch: faster movement = a little wider, never more than 14 percent.
  paintLens(Math.min(0.14, Math.abs(posSpring.vel) * 0.0002));
  // Keep going while anything still moves. Stop when the lens has landed and is gone.
  const moving =
    Math.abs(posSpring.goal - posSpring.v) > 0.2 || Math.abs(posSpring.vel) > 0.5 || Math.abs(outSpring.goal - outSpring.v) > 0.004 || Math.abs(outSpring.vel) > 0.02;
  if (moving || outSpring.goal > 0) {
    frame = requestAnimationFrame(loop);
  } else {
    // Fully gone: hide it completely and stop the loop.
    outSpring.v = 0;
    outSpring.vel = 0;
    paintLens(0);
    frame = 0;
    last = 0;
  }
}
// Make sure the loop is running.
function wake(): void {
  // Start it only if it is not running yet.
  if (frame === 0) frame = requestAnimationFrame(loop);
}

// The icon (SVG text) of a tab, or null when there is no such tab. The shortcut pills use it so they look like the dock.
export function tabIcon(id: string): string | null {
  // Look the tab up in the list.
  return list.find((tab) => tab.id === id)?.icon ?? null;
}

// Choose a tab by its id: show its page, light up its dock item, slide the pill, and tell the tabs who is on screen.
export function setTab(id: string): void {
  // An id that is not in the list is a mistake in the code, so say so clearly instead of showing nothing.
  if (!list.some((tab) => tab.id === id)) throw new Error(`setTab: there is no tab called "${id}"`);
  // Remember the choice.
  state.tab = id;
  // Show the chosen page and hide the others (tabs.css shows only the one with data-active="true").
  for (const [tabId, view] of views) view.dataset.active = String(tabId === id);
  // Light up the chosen dock item and dim the others.
  for (const [tabId, button] of buttons) {
    // The look reads data-active.
    button.dataset.active = String(tabId === id);
    // Screen readers read aria-pressed ("this button is on").
    button.setAttribute("aria-pressed", String(tabId === id));
  }
  // The same inside the lens (when it is not held, it shows the chosen tab).
  if (!holding) for (const [tabId, ghost] of ghosts) ghost.dataset.active = String(tabId === id);
  // Slide the dark pill under the chosen item.
  placePill();
  // Tell the tabs who is on screen now.
  syncActive();
}

// Build one item of the dock: only the icon (the name becomes a tooltip).
function makeItem(tab: Tab, tag: "button" | "div"): HTMLElement {
  // A real button for the dock, a plain box for the copy inside the lens.
  const item = document.createElement(tag);
  // The class for the item rules in tabs.css.
  item.className = "dock-item";
  // The icon in its own box.
  item.innerHTML = `<span class="dock-icon">${tab.icon}</span>`;
  // The name is not drawn (icons only, like the reference), but people still get it as a tooltip.
  item.title = tab.label;
  // Give the item back.
  return item;
}

// The mouse button went down on the dock: the lens comes out under the item that was pressed and starts following the cursor.
function press(event: PointerEvent): void {
  // Only the main (left) button, and only if the dock exists.
  if (event.button !== 0 || !dockEl) return;
  // Where the cursor is, in pixels from the dock's left edge (the dock may be a little scaled while it appears, so divide by that).
  const box = dockEl.getBoundingClientRect();
  const scale = box.width / dockEl.offsetWidth || 1;
  const x = (event.clientX - box.left) / scale;
  // Measure the lens: one item wide plus a little, and as tall as the dock plus what sticks out.
  lensW = buttons.get(state.tab)!.offsetWidth + LENS_EXTRA_W;
  lensH = dockEl.offsetHeight + 2 * LENS_OVER_Y;
  // Size the lens and the copy of the item row inside it (same size as the real dock, so the items line up).
  lensEl!.style.width = `${lensW}px`;
  lensEl!.style.height = `${lensH}px`;
  ghostRow!.style.width = `${dockEl.offsetWidth}px`;
  ghostRow!.style.height = `${dockEl.offsetHeight}px`;
  // The lens starts around the item that was pressed (if it was gone before) and then follows the cursor.
  if (outSpring.v < 0.05) posSpring.v = centerOf(itemAt(x));
  // Hold on to the mouse, so the lens keeps following even when the cursor leaves the dock sideways.
  dockEl.setPointerCapture(event.pointerId);
  // The mouse is held now.
  holding = true;
  tuneSprings();
  // The lens goes to the cursor and comes fully out.
  posSpring.goal = clampToItems(x);
  outSpring.goal = 1;
  // Start the animation.
  wake();
}

// Keep a position between the middle of the first item and the middle of the last item.
function clampToItems(x: number): number {
  // The tabs that are on (switched-off ones have no item), then the middle of the first and of the last of them.
  const on = list.filter((tab) => !off.has(tab.id));
  const first = centerOf(on[0].id);
  const lastCenter = centerOf(on[on.length - 1].id);
  // Pull the position into that range.
  return Math.min(lastCenter, Math.max(first, x));
}

// The cursor moved while the mouse is held: the lens follows it.
function drag(event: PointerEvent): void {
  // Only while the mouse is held.
  if (!holding || !dockEl) return;
  // The cursor's position in pixels from the dock's left edge (see press for the scale).
  const box = dockEl.getBoundingClientRect();
  const scale = box.width / dockEl.offsetWidth || 1;
  // The lens goes there.
  posSpring.goal = clampToItems((event.clientX - box.left) / scale);
  // Make sure the loop runs.
  wake();
}

// The mouse button went up (or the press was cancelled): choose the item under the lens and let the lens melt away.
function release(event: PointerEvent, choose: boolean): void {
  // Ignore a release that has no press before it.
  if (!holding || !dockEl) return;
  // The mouse is not held any more.
  holding = false;
  tuneSprings();
  // Let go of the mouse capture (it may already be gone, then this is harmless).
  if (dockEl.hasPointerCapture(event.pointerId)) dockEl.releasePointerCapture(event.pointerId);
  // The item under the lens.
  const id = itemAt(posSpring.v);
  // The lens settles on that item's middle and fades out.
  posSpring.goal = centerOf(id);
  outSpring.goal = 0;
  // Choose it (a press that was cancelled chooses nothing).
  if (choose && id !== state.tab) setTab(id);
  // Light up the right item inside the lens while it fades.
  paintLens(0);
  // Keep the loop running until the lens is gone.
  wake();
}

// Switch tabs on or off and the dock on or off (the Tabs settings). enabledIds = the tabs that stay on. The dock shows only when dockOn is true AND at least two tabs are on (one tab needs no bar to choose from). main.ts calls this once after initTabs and again whenever one of those settings changes.
export function setTabOptions(enabledIds: string[], dockOn: boolean): void {
  // Before initTabs there is nothing to switch, so do nothing.
  if (list.length === 0) return;
  // Keep only the ids that really are tabs, in the dock's order.
  const keep = list.filter((tab) => enabledIds.includes(tab.id)).map((tab) => tab.id);
  // If nothing is left, the first tab stays on, so there is always one tab to show.
  if (keep.length === 0) keep.push(list[0].id);
  // Forget the old "off" list and make it again from scratch.
  off.clear();
  // Walk through every tab: remember the ones that are off, and hide or show their dock items (the copy inside the lens too).
  for (const tab of list) {
    // Is this tab switched off?
    const isOff = !keep.includes(tab.id);
    // Remember it.
    if (isOff) off.add(tab.id);
    // tabs.css hides an item that carries data-off="true".
    buttons.get(tab.id)!.dataset.off = String(isOff);
    ghosts.get(tab.id)!.dataset.off = String(isOff);
  }
  // The dock bar itself: shown only with the setting on and two or more tabs on. It is written on the page's top element so tabs.css can hide the dock, and clickthrough.ts can stop reporting its rectangle.
  document.documentElement.dataset.dock = dockOn && keep.length > 1 ? "on" : "off";
  // If the chosen tab was switched off, go to the first tab that is on (setTab also puts the pill right). Otherwise only the pill needs a new place, because the items next to it may have moved.
  if (off.has(state.tab)) setTab(keep[0]);
  else placePill();
  // Tell click-through that the dock may have changed (it watches this message and sends Rust the new dock rectangle).
  window.dispatchEvent(new Event("notch-reshaped"));
}

// Build the tab system. main.ts calls this once with the list of tabs, the area inside the island (where the pages go) and the dock box (where the items go).
export function initTabs(tabs: Tab[], area: HTMLElement, dock: HTMLElement): void {
  // Remember the list and the dock box.
  list = tabs;
  dockEl = dock;
  // The dark pill behind the chosen item (it sits under the items).
  pillEl = document.createElement("div");
  pillEl.className = "dock-pill";
  // The row that holds the real items.
  const row = document.createElement("div");
  row.className = "dock-row";
  rowEl = row;
  // The lens: a glass capsule that holds a magnified copy of the item row.
  lensEl = document.createElement("div");
  lensEl.id = "dock-lens";
  // The copy of the item row inside the lens. It is only a picture, so screen readers skip it.
  ghostRow = document.createElement("div");
  ghostRow.className = "dock-row dock-ghost";
  ghostRow.setAttribute("aria-hidden", "true");
  lensEl.appendChild(ghostRow);
  // Put the parts into the dock: pill first (lowest), then the items, then the lens on top.
  dock.append(pillEl, row, lensEl);
  // Walk through the tabs: build each page and each dock item.
  for (const tab of tabs) {
    // Build the page of the tab and mark it with a class, so the CSS knows it is a tab page.
    const view = tab.build();
    // The class for the tab page rules in tabs.css.
    view.classList.add("tab-view");
    // Put the page into the island's tab area.
    area.appendChild(view);
    // Remember it by its id.
    views.set(tab.id, view);
    // The real item is a button, so the keyboard can reach it too.
    const button = makeItem(tab, "button") as HTMLButtonElement;
    // A plain button (not a form button).
    button.type = "button";
    // The name a screen reader says.
    button.setAttribute("aria-label", tab.label);
    // The mouse is handled by the dock (press, drag, release); this click only fires for the keyboard (Enter or Space has detail 0), so a mouse click does not choose twice.
    button.addEventListener("click", (event) => {
      if (event.detail === 0) setTab(tab.id);
    });
    // Put the button into the row and remember it by its id.
    row.appendChild(button);
    buttons.set(tab.id, button);
    // The look-alike inside the lens.
    const ghost = makeItem(tab, "div");
    ghostRow.appendChild(ghost);
    ghosts.set(tab.id, ghost);
  }
  // The mouse on the dock: press brings the lens out, moving drags it, letting go chooses.
  dock.addEventListener("pointerdown", press);
  dock.addEventListener("pointermove", drag);
  dock.addEventListener("pointerup", (event) => release(event, true));
  dock.addEventListener("pointercancel", (event) => release(event, false));
  // A click on a button or a field inside the tab area must NOT reach the island, because a click on the island closes it. A click on an empty part still closes it.
  area.addEventListener("click", (event) => {
    // Which thing was clicked.
    const target = event.target as HTMLElement;
    // If it is something you press or type in, keep the island open by stopping the click here.
    if (target.closest("button, input, select, textarea, a, [data-keep-open]")) event.stopPropagation();
  });
  // Choose the tab the state remembers (at the start it is the first one). If that id is unknown, fall back to the first tab.
  setTab(tabs.some((tab) => tab.id === state.tab) ? state.tab : tabs[0].id);
  // When the island opens or closes (notch.ts sends this message from setMode), tell the tabs again who is on screen and put the pill right (the dock has its real size by then).
  window.addEventListener("notch-mode-changed", () => {
    syncActive();
    placePill();
  });
}
