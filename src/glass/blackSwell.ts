// blackSwell.ts: the "water" effect of the black and colour themes (task 50, kept on the user's request): the island's edge swells out toward the cursor like a drop, the same way the glass themes do it. It can be switched off in Settings > Island ("Water edge").
import { listen } from "@tauri-apps/api/event"; // hears the messages Rust sends (here the cursor place)
import { getSetting } from "../settingsStore"; // the saved settings (here: is the water edge switched on)
import { dockDrop, dockWanted } from "../dockWater"; // how far the dock has dropped, and whether it is on its way out (the neck is drawn from these)
import { paintFill } from "../paint"; // the colour themes' painting, so their water wears it

const SWELL_PX = 16; // how far the edge swells out at most, in pixels (the same number as glass.ts)
const SWELL_SPREAD = 40; // how wide the swell is (the same bell shape as glass.ts)
const REACH = 56; // how far outside the island the cursor still makes it swell (the same as glass.ts)
const STEP = 2; // the outline is measured every 2 pixels
const DOCK_NECK = false as boolean; // the thin line of water between island and dock while the dock drops: switched off (user asked), in every theme

let mouseX = -9999; // the real cursor, in window pixels (Rust sends it because the window ignores the mouse)
let mouseY = -9999; // the real cursor, down the window
let bulgeX = 0; // the smoothed swell place, across
let bulgeY = 0; // the smoothed swell place, down
let bulgeK = 0; // how strong the swell is, 0 to 1
let lastFrame = 0; // the time of the previous frame
let canvas: HTMLCanvasElement | null = null; // the black drawing behind the island
let ctx: CanvasRenderingContext2D | null = null; // its pen
let drawn = false; // is something drawn on the canvas right now (so we clear it only once)

// ---- The drop neck between island and dock (task 127). The dock never reacts to the cursor (user, 2026-12-23). ----
let waterNeck: WaistParams | null = null; // the drop neck right now (any theme), for the glass shader to draw in Glass and Frost

// The numbers of an hourglass of water between the island and the dock: where it hangs, from where to where, how wide at the ends and how thin in the middle (all in window pixels).
export type WaistParams = { cx: number; top: number; bottom: number; halfEnd: number; halfWaist: number };

// The drop neck for the glass drawing (null = none now).
export function dockNeck(): WaistParams | null {
  return waterNeck; // the live numbers, they change every frame while the dock drops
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
  const target = document.documentElement.dataset.away === "true" || document.documentElement.dataset.homeEdit === "on" /* editing Home: the edge stays still, the cursor works right beside it */ || glassOn() || out >= REACH || cursorAtDock(rect) /* the cursor is at the dock: the island keeps its straight edge, so it never bulges into the dock */ ? 0 : 1 - out / REACH; // 1 with the cursor inside, fading to 0 at the reach
  if (bulgeK < 0.01 && target > 0) { bulgeX = mouseX; bulgeY = mouseY; } // swelling in from nothing: start right under the cursor
  bulgeK += (target - bulgeK) * (1 - Math.exp(-dt / 0.09)); // the strength follows with a little delay
  if (bulgeK < 0.003 && target === 0) bulgeK = 0; // fully gone
  if (bulgeK > 0) { // the place follows the cursor with a little delay
    bulgeX += (mouseX - bulgeX) * (1 - Math.exp(-dt / 0.06)); // across
    bulgeY += (mouseY - bulgeY) * (1 - Math.exp(-dt / 0.06)); // down
  }
  const neckNow = neckParams(rect); // the numbers of the thin neck between the island and the dock while the dock drops out (null = none now)
  waterNeck = neckNow; // share them with the glass shader (glass.ts), which draws them in the Glass and Frost themes
  const black = document.documentElement.dataset.theme === "default" && !document.documentElement.dataset.paint; // the neck is drawn in the black theme only; the glass themes draw this water in their own shader
  const neck = black && neckNow ? waistPath(neckNow) : null; // the neck as a shape (black theme only)
  const dockBox = neckNow ? (document.getElementById("dock")?.getBoundingClientRect() ?? null) : null; // the dock's box, needed only while there is a neck
  if (bulgeK <= 0 && !neck) { // nothing swells, no neck: wipe the drawing once
    if (drawn) { ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.clearRect(0, 0, canvas.width, canvas.height); drawn = false; } // clean canvas
    return; // done
  }
  const dpr = window.devicePixelRatio || 1; // screen pixel density
  const w = window.innerWidth; // window width in CSS pixels
  const h = Math.ceil(Math.max(rect.bottom, dockBox ? dockBox.bottom : 0) + 80); // enough room below the island AND the dock for the swell and the neck
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) { // size changed
    canvas.width = Math.round(w * dpr); // real pixels across
    canvas.height = Math.round(h * dpr); // real pixels down
    canvas.style.width = `${w}px`; // CSS size across
    canvas.style.height = `${h}px`; // CSS size down
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0); // draw in CSS pixels
  ctx.clearRect(0, 0, w, h); // wipe the last frame
  ctx.fillStyle = document.querySelector(".cb[data-drop=\"true\"]") ? "color-mix(in srgb, #000 88%, rgb(251 146 60) 12%)" : "#000"; // the island's black, or the warm tint the island shape wears while files are dragged over the Clipboard tab (the same mix as clipboard.css)
  const painted = !!document.documentElement.dataset.paint; // a colour theme?
  const skin = painted ? paintFill(ctx) : null; // its painting, carried past the edge
  if (skin) ctx.fillStyle = skin; // the water wears the theme instead of black
  if (bulgeK > 0 && (!painted || skin)) ctx.fill(swollenOutline(island, { x: bulgeX, y: bulgeY, k: bulgeK })); // the island outline, pushed out toward the cursor (a colour theme waits until its picture is ready, never black)
  canvas.style.zIndex = skin ? "1" : ""; // a colour theme's water lies OVER the island's shadow (still under its content), or the shadow draws a dark line across it
  if (skin && bulgeK > 0) { // then keep only what sticks out past the island
    const plain = swollenOutline(island, { x: bulgeX, y: bulgeY, k: 0 }); // the island without any swell
    ctx.globalCompositeOperation = "destination-out"; // the next fill rubs out
    ctx.fillStyle = "#000"; // any solid colour rubs out fully
    ctx.fill(plain); // the inside is the island's own painting
    ctx.globalCompositeOperation = "source-over"; // back to normal drawing
    ctx.strokeStyle = skin; // the same painting
    ctx.lineWidth = 1.5; // just enough to close the hair line between the water and the island
    ctx.stroke(plain);
  }
  if (neck) { ctx.fill(neck); } // the neck of the dock drop, in the island's black
  drawn = true; // something is on the canvas now
}

// Is the cursor at the open dock, under the island? Then the island keeps its straight edge and does not bulge into the dock. The dock itself is never moved.
function cursorAtDock(island: DOMRect): boolean {
  const box = document.getElementById("dock")?.getBoundingClientRect(); // where the dock is
  if (!box || document.getElementById("notch")?.dataset.mode !== "open" || mouseY <= island.bottom) return false; // closed, or the cursor is not below the island
  return Math.hypot(Math.max(box.left - mouseX, 0, mouseX - box.right), Math.max(box.top - mouseY, 0, mouseY - box.bottom)) < REACH; // close to the dock
}

// An hourglass shape: wide at the top and bottom (halfEnd) and thin in the middle (halfWaist), centred on cx, from top to bottom. Used by the drop neck.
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
  if (!DOCK_NECK || !dockWanted()) return null; // no neck when it is switched off, and otherwise only while the drop animation runs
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
  canvas.id = "black-swell"; // ghost.ts hides it by this name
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
