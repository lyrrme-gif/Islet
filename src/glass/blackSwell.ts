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
const DOCK_SWELL_PX = 10; // how far the dock's edge swells out at most (the dock is small, so less than the island's 16)
const DOCK_SWELL_SPREAD = 26; // how wide the dock's swell is (narrower than the island's 40)
const dockSwell = { x: 0, y: 0, k: 0 }; // the dock's own swell: place and strength, like the island's bulgeX / bulgeY / bulgeK
let bridgeX = 0; // where the water bridge between island and dock hangs, across
let bridgeK = 0; // how strong the bridge is (a spring, so it wobbles like a drop; it can go a little over 1)
let bridgeV = 0; // how fast the bridge strength is changing
let pullX = 0; // how far the dock is leaning sideways toward the cursor now, in pixels
let pullText = ""; // the last lean numbers written on the dock, so we write only when they change
let waterBridge: WaistParams | null = null; // the hover bridge between island and dock right now (any theme), for the glass shader (glass.ts) to draw in Glass and Frost
let waterNeck: WaistParams | null = null; // the drop neck between island and dock right now (any theme), for the glass shader to draw in Glass and Frost

// The numbers of an hourglass of water between the island and the dock: where it hangs, from where to where, how wide at the ends and how thin in the middle (all in window pixels).
export type WaistParams = { cx: number; top: number; bottom: number; halfEnd: number; halfWaist: number };

// What the glass drawing needs to give the dock the same water effect in the Glass and Frost themes (task 129): the dock's own swell (place and strength, window pixels), the hover bridge and the drop neck (null = none now).
export function dockWater(): { swell: { x: number; y: number; k: number }; bridge: WaistParams | null; neck: WaistParams | null } {
  return { swell: dockSwell, bridge: waterBridge, neck: waterNeck }; // the live numbers, they change every frame
}

// The dock's swell numbers on the dock's own scale (so the glass shader uses exactly the same ones as the black drawing).
export const DOCK_SWELL = { px: DOCK_SWELL_PX, spread: DOCK_SWELL_SPREAD };

// ---- Task 131: the Music tab's colour wash (task 130) also colours the dock's WATER ----
export const WASH_BLACK = 0.55; // how strong the wash lies on the black dock (the same 55 percent as tabs.css)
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

// The wash as a canvas gradient over the dock's box: the same two colours at the same strength as the capsule's own CSS wash, so the water around the dock matches it.
function washGradient(box: DOMRect, tint: DockTint): CanvasGradient {
  const dx = Math.sin((100 * Math.PI) / 180); // direction across
  const dy = -Math.cos((100 * Math.PI) / 180); // direction down
  const len = Math.abs(box.width * dx) + Math.abs(box.height * dy); // the gradient line's length
  const cx = box.left + box.width / 2; // the box's middle across
  const cy = box.top + box.height / 2; // and down
  const g = ctx!.createLinearGradient(cx - (dx * len) / 2, cy - (dy * len) / 2, cx + (dx * len) / 2, cy + (dy * len) / 2); // from the start to the end of the gradient line
  const alpha = WASH_BLACK * tint.k; // how strong the wash is now
  g.addColorStop(0, `rgba(${tint.a.map(Math.round).join(",")},${alpha})`); // the main colour at the start
  g.addColorStop(1, `rgba(${tint.b.map(Math.round).join(",")},${alpha})`); // its partner at the end
  return g;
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

// The dock's outline (a capsule: round at both ends) in window pixels, pushed out by the dock's own swell.
function capsuleOutline(rect: DOMRect, swell: { x: number; y: number; k: number }): Path2D {
  const r = Math.min(rect.height / 2, rect.width / 2); // the end roundness: half the height
  const x0 = rect.left; // left side
  const x1 = rect.right; // right side
  const y0 = rect.top; // top
  const y1 = rect.bottom; // bottom
  const points: [number, number, number, number][] = []; // outline points: x, y and the outward direction
  const add = (x: number, y: number, nx: number, ny: number) => points.push([x, y, nx, ny]); // add one point
  for (let x = x0 + r; x < x1 - r; x += STEP) add(x, y0, 0, -1); // top edge, going right (pushes up)
  for (let a = -Math.PI / 2; a <= Math.PI / 2; a += STEP / Math.max(r, 1)) add(x1 - r + Math.cos(a) * r, y0 + r + Math.sin(a) * r, Math.cos(a), Math.sin(a)); // the right end, round
  for (let x = x1 - r; x > x0 + r; x -= STEP) add(x, y1, 0, 1); // bottom edge, going left (pushes down)
  for (let a = Math.PI / 2; a <= Math.PI * 1.5; a += STEP / Math.max(r, 1)) add(x0 + r + Math.cos(a) * r, y0 + r + Math.sin(a) * r, Math.cos(a), Math.sin(a)); // the left end, round
  return bellPath(points, swell, DOCK_SWELL_PX, DOCK_SWELL_SPREAD); // push out and close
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
  const target = document.documentElement.dataset.away === "true" || glassOn() || out >= REACH ? 0 : 1 - out / REACH; // 1 with the cursor inside, fading to 0 at the reach
  if (bulgeK < 0.01 && target > 0) { bulgeX = mouseX; bulgeY = mouseY; } // swelling in from nothing: start right under the cursor
  bulgeK += (target - bulgeK) * (1 - Math.exp(-dt / 0.09)); // the strength follows with a little delay
  if (bulgeK < 0.003 && target === 0) bulgeK = 0; // fully gone
  if (bulgeK > 0) { // the place follows the cursor with a little delay
    bulgeX += (mouseX - bulgeX) * (1 - Math.exp(-dt / 0.06)); // across
    bulgeY += (mouseY - bulgeY) * (1 - Math.exp(-dt / 0.06)); // down
  }
  const dockBox = updateDock(rect, dt); // the dock reacts to the cursor too (its own swell, the water bridge, the lean); null = the dock is not out or water is off
  const neckNow = neckParams(rect); // the numbers of the thin neck between the island and the dock while the dock drops out (null = none now)
  const bridgeNow = dockBox ? bridgeParams(rect, dockBox) : null; // the numbers of the water bridge that stretches between island and dock while the cursor is between them
  waterNeck = neckNow; // share them with the glass shader (glass.ts), which draws them in the Glass and Frost themes
  waterBridge = bridgeNow; // the same for the bridge
  const black = document.documentElement.dataset.theme === "default"; // only the black theme is drawn here; the glass themes draw this water in their own shader
  const neck = black && neckNow ? waistPath(neckNow) : null; // the neck as a shape (black theme only)
  const bridge = black && bridgeNow ? waistPath(bridgeNow) : null; // the bridge as a shape (black theme only)
  const dockShape = black && dockBox && dockSwell.k > 0 ? capsuleOutline(dockBox, dockSwell) : null; // the dock's swollen outline (black theme only)
  if (bulgeK <= 0 && !neck && !bridge && !dockShape) { // nothing swells, no neck, no bridge: wipe the drawing once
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
  ctx.fillStyle = "#000"; // back to black for the dock's own swell
  if (dockShape) { // the dock's own swell
    ctx.fill(dockShape); // black first
    if (tint && tintBox) { ctx.fillStyle = washGradient(tintBox, tint); ctx.fill(dockShape); ctx.fillStyle = "#000"; } // then the same wash as on the capsule, so the swollen edge is not a black rim around a coloured dock
  }
  if (bridge) { ctx.fillStyle = bridgeNow ? waterFill(bridgeNow, tint, tintBox) : "#000"; ctx.fill(bridge); } // the water bridge between island and dock (a fade from black to the dock's colour while washed)
  drawn = true; // something is on the canvas now
}

// The dock reacts to the cursor like water (task 128): it swells toward the cursor, a wobbly bridge stretches from the island to it, and the dock leans, dips and grows a little. Black theme only (the glass themes draw their own). Returns the dock's box, or null when the dock is not out or this does not apply.
function updateDock(island: DOMRect, dt: number): DOMRect | null {
  const root = document.documentElement; // the page's top element holds the flags
  const dock = document.getElementById("dock"); // the dock box
  const notch = document.getElementById("notch"); // the island box (to know if it is open)
  const box = dock ? dock.getBoundingClientRect() : null; // where the dock is now (it includes its drop, lean and growth)
  const theme = root.dataset.theme; // which look is on: default (black), glass or frost
  const waterOn = theme === "glass" || theme === "frost" || (theme === "default" && getSetting("blackSwell") !== "off"); // the glass themes always have water; black only when the water edge setting is on
  const out = !!dock && !!box && !!notch && notch.dataset.mode === "open" && waterOn && root.dataset.away !== "true" && dockDrop() > 0.85 && box.width > 0 && (root.dataset.dock !== "off" || root.dataset.homeEdit === "on"); // island open, dock landed and visible, water on
  if (!dock || !box || !out) { // nothing to do: drop everything at once, so no black blob hangs around a fading dock
    dockSwell.k = 0; bridgeK = 0; bridgeV = 0; // forget the swell and the bridge
    if (dock) writePull(dock, 0, 0, 1, 0); // and put the dock back in its place
    return null; // no dock water now
  }
  const outX = Math.max(box.left - mouseX, 0, mouseX - box.right); // how far the cursor is outside the dock, sideways
  const outY = Math.max(box.top - mouseY, 0, mouseY - box.bottom); // and vertically
  const near = Math.hypot(outX, outY); // straight distance outside the dock (0 = on the dock)
  const target = near >= REACH ? 0 : 1 - near / REACH; // 1 on the dock, fading to 0 at the reach (the same reach as the island)
  if (dockSwell.k < 0.01 && target > 0) { dockSwell.x = mouseX; dockSwell.y = mouseY; } // swelling in from nothing: start right under the cursor
  dockSwell.k += (target - dockSwell.k) * (1 - Math.exp(-dt / 0.09)); // the strength follows with a little delay
  if (dockSwell.k < 0.003 && target === 0) dockSwell.k = 0; // fully gone
  if (dockSwell.k > 0) { // the place follows the cursor with a little delay
    dockSwell.x += (mouseX - dockSwell.x) * (1 - Math.exp(-dt / 0.06)); // across
    dockSwell.y += (mouseY - dockSwell.y) * (1 - Math.exp(-dt / 0.06)); // down
  }
  // The bridge: strong while the cursor is in the gap between the island and the dock, weaker on the dock, gone far away.
  const gapX = Math.max(box.left - mouseX, 0, mouseX - box.right); // sideways distance to the gap (it is as wide as the dock)
  const gapY = Math.max(island.bottom - mouseY, 0, mouseY - box.top); // vertical distance to the gap between island bottom and dock top
  const gap = Math.hypot(gapX, gapY); // straight distance to the gap (0 = the cursor is in it)
  const bTarget = gap >= REACH ? 0 : 1 - gap / REACH; // 1 in the gap, fading to 0 at the reach
  bridgeV += (260 * (bTarget - bridgeK) - 15 * bridgeV) * dt; // a spring pulls the strength to its goal; the low friction lets it overshoot and wobble like a drop
  bridgeK += bridgeV * dt; // move
  if (bridgeK < 0) { bridgeK = 0; bridgeV = 0; } // never negative
  if (bTarget === 0 && bridgeK < 0.01 && Math.abs(bridgeV) < 0.05) { bridgeK = 0; bridgeV = 0; } // arrived at nothing: stop exactly
  if (bridgeK < 0.02) bridgeX = mouseX; // a new bridge starts right under the cursor
  else bridgeX += (mouseX - bridgeX) * (1 - Math.exp(-dt / 0.07)); // then it follows the cursor with a little delay
  // The lean: the dock is pulled sideways toward the cursor, sinks a little as the water stretches, and swells a hair while the cursor is on it.
  const centre = box.left + box.width / 2 - pullX; // where the dock would be without the lean
  const swellK = Math.min(1, dockSwell.k); // the dock's swell strength, capped at 1
  const nextX = Math.max(-7, Math.min(7, (mouseX - centre) * 0.05)) * swellK; // sideways lean in pixels (at most 7)
  const nextY = 3.5 * Math.min(bridgeK, 1.2); // how far it sinks, in pixels (follows the wobbling bridge)
  writePull(dock, nextX, nextY, 1 + 0.035 * swellK, Math.max(Math.min(bridgeK, 1), swellK)); // write them on the dock for tabs.css (the last number fades the dock's faint edge while it is swollen or bridged)
  return box; // the dock's box, for drawing
}

// Write the lean numbers on the dock as CSS variables (tabs.css turns them into movement), only when they changed, and tell click-through to look again so the dock's click box follows.
function writePull(dock: HTMLElement, x: number, y: number, grow: number, bridge: number): void {
  const text = `${x.toFixed(2)},${y.toFixed(2)},${grow.toFixed(3)},${bridge.toFixed(2)}`; // the four numbers as one short text
  if (text === pullText) return; // nothing changed
  pullText = text; // remember
  pullX = x; // remember the lean, so the next frame can work out where the dock would be without it
  dock.style.setProperty("--dock-pull-x", `${x.toFixed(2)}px`); // sideways lean
  dock.style.setProperty("--dock-pull-y", `${y.toFixed(2)}px`); // sink
  dock.style.setProperty("--dock-grow", grow.toFixed(3)); // growth factor
  dock.style.setProperty("--dock-bridge", bridge.toFixed(2)); // how much the water bridge holds (the faint dock edge fades with it)
  window.dispatchEvent(new Event("notch-reshaped")); // click-through must follow the dock while it leans
}

// The numbers of the water bridge between the island's bottom and the dock's top: a short hourglass that wobbles with the spring and follows the cursor sideways. null = no bridge now.
function bridgeParams(island: DOMRect, box: DOMRect): WaistParams | null {
  const s = bridgeK; // the strength, 0 to a little over 1
  if (s < 0.25) return null; // too weak: the water has already let go (a thinner bridge would only be a hairline thread)
  const top = island.bottom - 3; // start 3 pixels inside the island, so no seam shows
  const bottom = box.top + 3; // end 3 pixels inside the dock
  if (bottom - top < 8) return null; // the dock still touches the island: no bridge to draw
  const lo = Math.max(box.left + 20, island.left + 30); // the bridge stays 20 pixels inside the dock's ends and 30 inside the island's
  const hi = Math.min(box.right - 20, island.right - 30); // the same on the right
  const cx = lo < hi ? Math.max(lo, Math.min(hi, bridgeX)) : box.left + box.width / 2; // where it hangs (the middle if there is no room)
  return { cx, top, bottom, halfEnd: 18 * s, halfWaist: 9 * s * s }; // wide ends, thin waist (thinner faster as it weakens)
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
