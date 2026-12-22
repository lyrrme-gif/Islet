// blackSwell.ts: the "water" effect of the black theme (task 50, kept on the user's request): the island's edge swells out toward the cursor like a drop, the same way the glass themes do it. It can be switched off in Settings > Island ("Water edge").
import { listen } from "@tauri-apps/api/event"; // hears the messages Rust sends (here the cursor place)
import { getSetting } from "../settingsStore"; // the saved settings (here: is the water edge switched on)
import { dockDrop, dockWanted } from "../dockWater"; // how far the dock has dropped, and whether it is on its way out (the neck is drawn from these)

const SWELL_PX = 16; // how far the edge swells out at most, in pixels (the same number as glass.ts)
const SWELL_SPREAD = 40; // how wide the swell is (the same bell shape as glass.ts)
const REACH = 56; // how far outside the island the cursor still makes it swell (the same as glass.ts)
const STEP = 2; // the outline is measured every 2 pixels

let mouseX = -9999; // the real cursor, in window pixels (Rust sends it because the window ignores the mouse)
let mouseY = -9999; // the real cursor, down the window
let bulgeX = 0; // the smoothed swell place, across
let bulgeY = 0; // the smoothed swell place, down
let bulgeK = 0; // how strong the swell is, 0 to 1
let lastFrame = 0; // the time of the previous frame
let canvas: HTMLCanvasElement | null = null; // the black drawing behind the island
let ctx: CanvasRenderingContext2D | null = null; // its pen
let drawn = false; // is something drawn on the canvas right now (so we clear it only once)

// ---- Task 128: the dock reacts to the cursor like water too ----
const DOCK_SWELL_PX = 0; // the dock does NOT swell any more (2026-12-22): on so small a capsule it made a lopsided lump
const DOCK_SWELL_SPREAD = 26; // how wide the dock's swell is (narrower than the island's 40)
const dockSwell = { x: 0, y: 0, k: 0 }; // the dock's own swell: place and strength, like the island's bulgeX / bulgeY / bulgeK
let pullX = 0; // how far the dock is leaning sideways toward the cursor now, in pixels
let pullText = ""; // the last lean numbers written on the dock, so we write only when they change
let waterNeck: WaistParams | null = null; // the drop neck between island and dock right now (any theme), for the glass shader to draw in Glass and Frost

// The numbers of an hourglass of water between the island and the dock: where it hangs, from where to where, how wide at the ends and how thin in the middle (all in window pixels).
export type WaistParams = { cx: number; top: number; bottom: number; halfEnd: number; halfWaist: number };

// What the glass drawing needs to give the dock the same water effect in the Glass and Frost themes (task 129): the dock's own swell (place and strength, window pixels), the hover bridge and the drop neck (null = none now).
export function dockWater(): { swell: { x: number; y: number; k: number }; bridge: WaistParams | null; neck: WaistParams | null } {
  return { swell: dockSwell, bridge: null /* no hover bridge any more (2026-12-22): it looked like a stub on the dock */, neck: waterNeck }; // the live numbers, they change every frame
}

// The dock's swell numbers on the dock's own scale (so the glass shader uses exactly the same ones as the black drawing).
export const DOCK_SWELL = { px: DOCK_SWELL_PX, spread: DOCK_SWELL_SPREAD };

// ---- Task 131: the Music tab's colour wash (task 130) also colours the dock's WATER ----
export const WASH_BLACK = 0.08; // how much colour the drop neck picks up where it meets the black dock (the dock's top is nearly black, its colour is in the rim and the bottom light)
export const WASH_GLASS = 0.28; // how strong it lies on the glass dock (drawn in the glass shader)
export type DockTint = { k: number; a: number[]; b: number[] }; // the wash now: strength 0..1 and the two colours (red, green, blue, 0 to 255)

// Turn the text of a colour custom property ("rgb(250, 205, 70)", or "color(srgb 0.98 0.8 0.27)" while it glides) into three numbers 0..255.
function readRgb(text: string): number[] {
  const nums = (text.match(/[\d.]+/g) ?? []).map(Number); // every number in the text
  if (nums.length < 3) return [0, 0, 0]; // nothing readable: black
  return text.trim().startsWith("color(") ? nums.slice(0, 3).map((v) => v * 255) : nums.slice(0, 3); // color(srgb ...) counts 0..1, rgb() counts 0..255
}

// The colour wash the dock wears right now (music.ts writes --dock-tint and the two colours on it, tabs.css fades them, so these are the live gliding numbers). null = no wash at all.
export function dockTintNow(): DockTint | null {
  const dock = document.getElementById("dock"); // the dock under the open island
  if (!dock) return null; // not on this page
  const cs = getComputedStyle(dock); // its live style (the glide shows up here every frame)
  const k = parseFloat(cs.getPropertyValue("--dock-tint")) || 0; // 0 = normal, 1 = full wash
  if (k <= 0.003) return null; // too faint to see
  return { k: Math.min(1, k), a: readRgb(cs.getPropertyValue("--dock-tint-a")), b: readRgb(cs.getPropertyValue("--dock-tint-b")) }; // the two cover colours
}

// How far along the dock's wash gradient (CSS: 100 degrees, so mostly left to right and a little downward) the point (x, y) lies, 0 at the start and 1 at the end.
function washT(box: DOMRect, x: number, y: number): number {
  const dx = Math.sin((100 * Math.PI) / 180); // the gradient direction across (0.985)
  const dy = -Math.cos((100 * Math.PI) / 180); // and down (0.174)
  const len = Math.abs(box.width * dx) + Math.abs(box.height * dy); // the length of the gradient line (the CSS rule)
  return Math.max(0, Math.min(1, ((x - (box.left + box.width / 2)) * dx + (y - (box.top + box.height / 2)) * dy) / len + 0.5)); // the place along it
}

// What colour the washed black dock has at one place (black plus the wash), as red, green, blue 0..255: used for the bottom end of the neck and the bridge.
function washedBlackAt(box: DOMRect, tint: DockTint, x: number, y: number): number[] {
  const t = washT(box, x, y); // where along the wash this place lies
  const s = WASH_BLACK * tint.k; // wash strength; over black the colour is simply the wash colour times its strength
  return tint.a.map((v, i) => (v + (tint.b[i] - v) * t) * s); // the mix of the two colours, dimmed by the strength
}

// How to fill a neck or a bridge: plain black normally. While the dock is washed it is a fade from the island's black (top) to the dock's washed colour, but the dock colour takes over EARLY (full by 60 percent of the way down) and only the part next to the island fades, so the water looks like the dock reaching up, not a dark rod stuck on a lighter dock (task 132).
function waterFill(w: WaistParams, tint: DockTint | null, box: DOMRect | null): string | CanvasGradient {
  if (!tint || !box || !ctx) return "#000"; // no wash: plain black
  const c = washedBlackAt(box, tint, w.cx, box.top + 2); // the dock's colour at the place where it hangs
  const g = ctx.createLinearGradient(0, w.top, 0, w.bottom); // from the island's bottom to the dock's top
  for (const [at, part] of [[0, 0], [0.2, 0.3], [0.4, 0.75], [0.6, 1], [1, 1]]) g.addColorStop(at, `rgb(${c.map((v) => Math.round(v * part)).join(",")})`); // black at the island, then an eased rise to the full dock colour (the same colour all the way into the dock)
  return g;
}

// Should this black water stay out of the way? Yes when a glass theme draws the real effect, or when the person switched the water edge off.
function glassOn(): boolean {
  const theme = document.documentElement.dataset.theme; // the theme word on the page
  return theme === "glass" || theme === "frost" || getSetting("blackSwell") === "off"; // glass has its own, or the setting is off
}

// Where the swell is now, for musicWave.ts (it uses the same numbers as for the glass). null = no swell.
export function demoSwell(): { x: number; y: number; k: number } | null {
  if (glassOn() || bulgeK <= 0) return null; // glass has its own, or nothing swells
  return { x: bulgeX, y: bulgeY, k: bulgeK }; // window pixels already
}

// The island box's outline in window pixels, pushed out by the swell. Used for the black water here and by musicAura.ts, so both have the same edge.
export function swollenOutline(island: HTMLElement, swell: { x: number; y: number; k: number }): Path2D {
  const rect = island.getBoundingClientRect(); // where the island is
  const r = Math.max(0, Math.min(parseFloat(getComputedStyle(island).borderBottomLeftRadius) || 0, rect.width / 2, rect.height / 2)); // the bottom corner roundness
  const floating = document.documentElement.dataset.look === "floating"; // the floating pill has ALL four corners round (the attached notch has a flat top)
  const tr = floating ? Math.max(0, Math.min(parseFloat(getComputedStyle(island).borderTopLeftRadius) || r, rect.width / 2, rect.height / 2)) : 0; // the top corner roundness (0 when attached)
  const x0 = rect.left; // left side
  const x1 = rect.right; // right side
  const y0 = rect.top; // top (flat and flush with the screen edge when attached, free with a gap when floating)
  const y1 = rect.bottom; // bottom
  const points: [number, number, number, number][] = []; // outline points: x, y and the outward direction (nx, ny)
  const add = (x: number, y: number, nx: number, ny: number) => points.push([x, y, nx, ny]); // add one point
  if (tr > 0) { // floating: the top left corner, from the left side round to the top edge (pushes outward along the curve)
    for (let a = Math.PI; a <= Math.PI * 1.5; a += STEP / Math.max(tr, 1)) add(x0 + tr + Math.cos(a) * tr, y0 + tr + Math.sin(a) * tr, Math.cos(a), Math.sin(a));
  }
  for (let x = x0 + tr; x < x1 - tr; x += STEP) add(x, y0, 0, -1); // top edge, going right (pushes up)
  if (tr > 0) { // floating: the top right corner
    for (let a = Math.PI * 1.5; a <= Math.PI * 2; a += STEP / Math.max(tr, 1)) add(x1 - tr + Math.cos(a) * tr, y0 + tr + Math.sin(a) * tr, Math.cos(a), Math.sin(a));
  }
  for (let y = y0 + tr; y < y1 - r; y += STEP) add(x1, y, 1, 0); // right side, going down (pushes right)
  for (let a = 0; a <= Math.PI / 2; a += STEP / Math.max(r, 1)) add(x1 - r + Math.cos(a) * r, y1 - r + Math.sin(a) * r, Math.cos(a), Math.sin(a)); // bottom right corner (pushes outward along the curve)
  for (let x = x1 - r; x > x0 + r; x -= STEP) add(x, y1, 0, 1); // bottom edge, going left (pushes down)
  for (let a = Math.PI / 2; a <= Math.PI; a += STEP / Math.max(r, 1)) add(x0 + r + Math.cos(a) * r, y1 - r + Math.sin(a) * r, Math.cos(a), Math.sin(a)); // bottom left corner
  for (let y = y1 - r; y > y0 + tr; y -= STEP) add(x0, y, -1, 0); // left side, going up (pushes left); stops under the top left corner when floating
  return bellPath(points, swell); // push every point outward by the swell bell and close the shape
}

// Push a list of outline points outward by a bell-shaped swell and return the closed shape. The island uses the big default swell, the dock a smaller one.
function bellPath(points: [number, number, number, number][], swell: { x: number; y: number; k: number }, px = SWELL_PX, spread = SWELL_SPREAD): Path2D {
  const path = new Path2D(); // the swollen shape
  points.forEach(([x, y, nx, ny], i) => { // every point, moved outward by the swell bell
    const dx = x - swell.x; // sideways distance to the swell's middle
    const dy = y - swell.y; // vertical distance
    const push = swell.k * px * Math.exp(-(dx * dx + dy * dy) / (2 * spread * spread)); // the same bell as the glass shader
    if (i === 0) path.moveTo(x + nx * push, y + ny * push); else path.lineTo(x + nx * push, y + ny * push); // the outline
  });
  path.closePath(); // back to the start
  return path;
}

// One frame: ease the swell toward the cursor, then draw the black swollen outline.
function frame(now: number): void {
  requestAnimationFrame(frame); // come back next frame
  const island = document.getElementById("notch"); // the island box
  if (!canvas || !ctx || !island) return; // not built yet
  const rect = island.getBoundingClientRect(); // where the island is
  const dt = lastFrame ? Math.min(0.05, (now - lastFrame) / 1000) : 0.016; // seconds since the last frame
  lastFrame = now; // remember
  const outX = Math.max(rect.left - mouseX, 0, mouseX - rect.right); // how far the cursor is outside the island, sideways
  const outY = Math.max(rect.top - mouseY, 0, mouseY - rect.bottom); // and downwards
  const out = Math.hypot(outX, outY); // straight distance outside (0 = cursor inside)
  const target = document.documentElement.dataset.away === "true" || document.documentElement.dataset.homeEdit === "on" /* editing Home: the edge stays still, the cursor works right beside it */ || glassOn() || out >= REACH || (dockSwell.k > 0 && mouseY > rect.bottom) /* the cursor is at the dock: the island keeps its straight edge, so it never bulges into the dock */ ? 0 : 1 - out / REACH; // 1 with the cursor inside, fading to 0 at the reach
  if (bulgeK < 0.01 && target > 0) { bulgeX = mouseX; bulgeY = mouseY; } // swelling in from nothing: start right under the cursor
  bulgeK += (target - bulgeK) * (1 - Math.exp(-dt / 0.09)); // the strength follows with a little delay
  if (bulgeK < 0.003 && target === 0) bulgeK = 0; // fully gone
  if (bulgeK > 0) { // the place follows the cursor with a little delay
    bulgeX += (mouseX - bulgeX) * (1 - Math.exp(-dt / 0.06)); // across
    bulgeY += (mouseY - bulgeY) * (1 - Math.exp(-dt / 0.06)); // down
  }
  const dockBox = updateDock(dt); // the dock leans toward the cursor; null = the dock is not out or the switch is off
  const neckNow = neckParams(rect); // the numbers of the thin neck between the island and the dock while the dock drops out (null = none now)
  waterNeck = neckNow; // share them with the glass shader (glass.ts), which draws them in the Glass and Frost themes
  const black = document.documentElement.dataset.theme === "default"; // only the black theme is drawn here; the glass themes draw this water in their own shader
  const neck = black && neckNow ? waistPath(neckNow) : null; // the neck as a shape (black theme only)
  if (bulgeK <= 0 && !neck) { // nothing swells, no neck: wipe the drawing once
    if (drawn) { ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.clearRect(0, 0, canvas.width, canvas.height); drawn = false; } // clean canvas
    return; // done
  }
  const dpr = window.devicePixelRatio || 1; // screen pixel density
  const w = window.innerWidth; // window width in CSS pixels
  const h = Math.ceil(Math.max(rect.bottom, dockBox ? dockBox.bottom : 0) + 80); // enough room below the island AND the dock for the swells, the neck and the bridge
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) { // size changed
    canvas.width = Math.round(w * dpr); // real pixels across
    canvas.height = Math.round(h * dpr); // real pixels down
    canvas.style.width = `${w}px`; // CSS size across
    canvas.style.height = `${h}px`; // CSS size down
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0); // draw in CSS pixels
  ctx.clearRect(0, 0, w, h); // wipe the last frame
  ctx.fillStyle = "#000"; // the island's black
  if (bulgeK > 0) ctx.fill(swollenOutline(island, { x: bulgeX, y: bulgeY, k: bulgeK })); // the island outline, pushed out toward the cursor
  const tint = dockBox || neckNow ? dockTintNow() : null; // the Music tab's colour wash on the dock right now (null = none), so the dock's water wears it too (task 131)
  const tintBox = tint ? (dockBox ?? document.getElementById("dock")?.getBoundingClientRect() ?? null) : null; // the dock's box, which the wash gradient is laid over
  if (neck) { ctx.fillStyle = neckNow ? waterFill(neckNow, tint, tintBox) : "#000"; ctx.fill(neck); } // the neck of the dock drop (a fade from the island's black to the dock's colour while washed)
  drawn = true; // something is on the canvas now
}

// The dock reacts to the cursor: it leans a few pixels toward it and grows a hair. Its shape never changes. Returns the dock's box, or null when the dock is not out or the switch is off.
function updateDock(dt: number): DOMRect | null {
  const root = document.documentElement; // the page's top element holds the flags
  const dock = document.getElementById("dock"); // the dock box
  const notch = document.getElementById("notch"); // the island box (to know if it is open)
  const box = dock ? dock.getBoundingClientRect() : null; // where the dock is now
  const on = getSetting("dockWater") !== "off"; // Settings > Island > Dock water
  const out = !!dock && !!box && !!notch && notch.dataset.mode === "open" && on && root.dataset.away !== "true" && dockDrop() > 0.85 && box.width > 0 && root.dataset.dock !== "off" && root.dataset.homeEdit !== "on"; // island open, dock landed and visible (never while it holds the Home edit shelf: that bar must not move)
  if (!dock || !box || !out) { // nothing to do
    dockSwell.k = 0; // forget how near the cursor was
    if (dock) writePull(dock, 0, 0, 1); // put the dock back in its place
    return null;
  }
  const outX = Math.max(box.left - mouseX, 0, mouseX - box.right); // how far the cursor is outside the dock, sideways
  const outY = Math.max(box.top - mouseY, 0, mouseY - box.bottom); // and vertically
  const near = Math.hypot(outX, outY); // straight distance outside the dock (0 = on the dock)
  const target = near >= REACH ? 0 : 1 - near / REACH; // 1 on the dock, fading to 0 at the reach
  dockSwell.k += (target - dockSwell.k) * (1 - Math.exp(-dt / 0.09)); // follow with a little delay
  if (dockSwell.k < 0.003 && target === 0) dockSwell.k = 0; // fully gone
  const centre = box.left + box.width / 2 - pullX; // where the dock would be without the lean
  const k = Math.min(1, dockSwell.k); // nearness, capped at 1
  writePull(dock, Math.max(-5, Math.min(5, (mouseX - centre) * 0.05)) * k, 0, 1 + 0.035 * k); // lean and grow
  return box;
}

// Write the lean numbers on the dock as CSS variables (tabs.css turns them into movement), only when they changed, and tell click-through to look again so the dock's click box follows.
function writePull(dock: HTMLElement, x: number, y: number, grow: number): void {
  const text = `${x.toFixed(2)},${y.toFixed(2)},${grow.toFixed(3)}`; // the three numbers as one short text
  if (text === pullText) return; // nothing changed
  pullText = text; // remember
  pullX = x; // remember the lean, so the next frame can work out where the dock would be without it
  dock.style.setProperty("--dock-pull-x", `${x.toFixed(2)}px`); // sideways lean
  dock.style.setProperty("--dock-pull-y", `${y.toFixed(2)}px`); // sink
  dock.style.setProperty("--dock-grow", grow.toFixed(3)); // growth factor
  window.dispatchEvent(new Event("notch-reshaped")); // click-through must follow the dock while it leans
}

// An hourglass shape: wide at the top and bottom (halfEnd) and thin in the middle (halfWaist), centred on cx, from top to bottom. Used by the drop neck and the hover bridge.
function waistPath(p: WaistParams): Path2D {
  const { cx, top, bottom, halfEnd, halfWaist } = p; // the numbers of the hourglass
  const pull = 2 * halfWaist - halfEnd; // where the curve's control point sits so the middle gets exactly the waist width
  const mid = (top + bottom) / 2; // halfway between top and bottom
  const path = new Path2D(); // the shape
  path.moveTo(cx - halfEnd, top); // start on the left, at the top
  path.quadraticCurveTo(cx - pull, mid, cx - halfEnd, bottom); // the left side curves in to the waist and out again
  path.lineTo(cx + halfEnd, bottom); // across the bottom end
  path.quadraticCurveTo(cx + pull, mid, cx + halfEnd, top); // the right side curves in and out again
  path.closePath(); // back to the start
  return path;
}

// The numbers of the thin neck that joins the island and the dock while the dock drops out, like a drop of water that is about to let go (task 127). It is wide while the dock is close, thins to a waist as the dock falls away and is gone when the dock is in its place. null = nothing now (drop switched off, dock not out, or no gap yet). Works in every theme (black draws it here, glass in its shader).
function neckParams(island: DOMRect): WaistParams | null {
  if (!dockWanted()) return null; // only while the drop animation runs
  const dock = document.getElementById("dock"); // the dock box
  if (!dock) return null; // no dock on this page
  const strength = Math.max(0, Math.min(1, (1 - dockDrop()) / 0.6)); // 1 while the dock is still close to the island, 0 once it is in its place
  if (strength <= 0.01) return null; // the neck has snapped
  const box = dock.getBoundingClientRect(); // where the dock is right now (it includes the slide and the growth)
  const top = island.bottom - 2; // start 2 pixels inside the island, so no seam shows
  const bottom = box.top + 2; // end 2 pixels inside the dock, for the same reason
  if (bottom - top < 6) return null; // the dock still touches the island: no neck to draw yet
  const cx = box.left + box.width / 2; // the middle of the dock (the neck hangs from the middle)
  return { cx, top, bottom, halfEnd: 16 * strength, halfWaist: 8 * strength * strength }; // wide ends, a waist that thins faster than the ends
}

// Start the demo. main.ts calls this once.
export function initBlackSwell(): void {
  canvas = document.createElement("canvas"); // the drawing behind the island
  canvas.style.cssText = "position:fixed;left:0;top:0;pointer-events:none;"; // over the window's top, never catches the mouse
  ctx = canvas.getContext("2d"); // the pen
  const app = document.getElementById("app"); // the page's main box
  if (app) app.insertBefore(canvas, app.firstChild); // behind the island and its black shape, like the glass
  listen<[number, number]>("cursor-pos", (event) => { // Rust tells us where the real cursor is
    mouseX = event.payload[0]; // across
    mouseY = event.payload[1]; // down
  }).catch(() => {}); // a plain browser tab (no Rust) just never swells
  requestAnimationFrame(frame); // start drawing
}
