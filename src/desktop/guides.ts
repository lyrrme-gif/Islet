// guides.ts: a see-through, click-through sheet over the screen that draws the snapping lines while a widget is dragged.
import { listen } from "@tauri-apps/api/event"; // messages from the dragged widget
import { getCurrentWindow } from "@tauri-apps/api/window"; // where this sheet is

document.body.className = "guides"; // its look
document.getElementById("card")!.remove(); // no card here
const upright = document.body.appendChild(document.createElement("i")), flat = document.body.appendChild(document.createElement("i")); // the two lines
upright.className = "upright"; flat.className = "flat";
upright.hidden = flat.hidden = true;
void listen<{ x: number | null; y: number | null }>("desk-guides", async ({ payload }) => { // screen dots
  const origin = await getCurrentWindow().innerPosition();
  upright.hidden = payload.x === null; flat.hidden = payload.y === null;
  if (payload.x !== null) upright.style.left = `${Math.round((payload.x - origin.x) / devicePixelRatio)}px`;
  if (payload.y !== null) flat.style.top = `${Math.round((payload.y - origin.y) / devicePixelRatio)}px`;
});
