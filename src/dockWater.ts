// dockWater.ts: the dock DROPS out of the island like a drop of water (task 127). When the island has opened, the dock hangs under its bottom edge, then falls into its place with a little bounce and grows to full size. The black theme also draws a thin neck of black between the island and the dock while it separates (that part is in blackSwell.ts, it asks this file how far the drop is). When the island closes the dock lifts back up and fades fast.
// The motion is a spring worked out here on every frame; the result is written on the dock as the CSS variable --dock-drop (0 = tucked under the island, 1 = in its place, a little more than 1 = the bounce). tabs.css turns that number into position, size and see-through.
import { getSetting } from "./settingsStore"; // the saved settings (Island > Dock drop)

let drop = 0; // where the drop is now: 0 tucked under the island, 1 in its place (above 1 for a moment = the bounce)
let speed = 0; // how fast it moves, per second
let want = 0; // where it should go: 1 = in its place, 0 = tucked under the island
let openSince = -1; // when the island became open (frame time), -1 = it is not open
let lastFrame = 0; // the time of the previous frame
let lastWritten = ""; // the last number written on the dock, so we write only when it changed
let moving = false; // is the dock moving right now (to tell click-through once at the start)
const calm = window.matchMedia("(prefers-reduced-motion: reduce)"); // true when the person asked Windows for less motion: then no bounce, no neck

// How far the drop is now (blackSwell.ts draws the neck from this).
export function dockDrop(): number {
  return drop; // 0 .. a little over 1
}

// Is the dock on its way in (or in place)? false while the island is closed or still landing. The neck is only drawn while this is true.
export function dockWanted(): boolean {
  return want === 1 && !calm.matches && getSetting("dockDrop") !== "off"; // the drop animation must be on and not "less motion"
}

// Should the dock be out at all right now? The island must be open and not hiding or away.
function islandOpen(island: HTMLElement): boolean {
  const root = document.documentElement; // the page's top element holds the hide flags
  return island.dataset.mode === "open" && root.dataset.away !== "true" && root.dataset.touched !== "true" && root.dataset.hidden !== "true"; // open and not slid away
}

// Start the spring. main.ts calls this once with the island box and the dock box.
export function initDockWater(island: HTMLElement, dock: HTMLElement): void {
  function frame(now: number): void {
    requestAnimationFrame(frame); // come back on the next frame
    const dt = lastFrame ? Math.min(0.033, (now - lastFrame) / 1000) : 0.016; // seconds since the last frame (capped, so a lag spike never throws the spring)
    lastFrame = now; // remember
    const open = islandOpen(island); // should the dock be out?
    if (open && openSince < 0) openSince = now; // the island just opened: start the wait
    if (!open) openSince = -1; // closed: forget it
    const animated = getSetting("dockDrop") !== "off" && !calm.matches; // the drop animation is wanted
    const wait = animated ? 230 : 200; // wait until the island has nearly landed (it glides about 0.4 s)
    want = open && now - openSince >= wait ? 1 : 0; // time to go out?
    if (calm.matches) { drop = want; speed = 0; } // less motion: no spring, it just appears or goes
    else {
      // The spring: a bouncy one for coming out (it overshoots a little), a firm one without a bounce for going back.
      const stiff = want === 1 ? (animated ? 210 : 500) : 600; // how hard it pulls toward the goal
      const damp = want === 1 && animated ? 15 : 2 * Math.sqrt(stiff); // how much it is slowed (the smaller, the more it bounces)
      speed += (stiff * (want - drop) - damp * speed) * dt; // pull toward the goal, minus friction
      drop += speed * dt; // move
      if (Math.abs(want - drop) < 0.0005 && Math.abs(speed) < 0.01) { drop = want; speed = 0; } // arrived: stop exactly
    }
    const text = Math.max(0, drop).toFixed(4); // the number for CSS (never below 0)
    if (text !== lastWritten) { // only when it changed (a resting dock costs nothing)
      lastWritten = text; // remember
      dock.style.setProperty("--dock-drop", text); // tabs.css reads it
      if (!moving) { moving = true; window.dispatchEvent(new Event("notch-reshaped")); } // click-through must follow the dock while it moves
    } else if (moving) {
      moving = false; // it has stopped
      window.dispatchEvent(new Event("notch-reshaped")); // one more look so the final place is sent
    }
  }
  requestAnimationFrame(frame); // start
}
