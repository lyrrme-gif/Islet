// flipclock.ts: the FLIP CLOCK widget: the hour and the minute on two cards. In the GLASS look the cards are Islet's liquid glass.
import { el, widget } from "./islandwidgets"; // the shared widget frame
import { getSetting } from "../settingsStore"; // 12 or 24 hour clock
import { makeGlass } from "../desktop/glass"; // the same glass as Islet's Glass theme

let box: HTMLElement; // the widget's box
let glass: ReturnType<typeof makeGlass> | undefined; // the glass drawer, made when first needed
let drawn = ""; // the size the glass shapes were drawn for
let taken = 0; // when the last picture of the desktop was taken

// Draw the glass behind the two cards (only in the glass look).
function paintGlass(): void {
  if (box.dataset.look !== "glass" || !box.isConnected) return; // another look, or not on screen
  const canvas = box.querySelector("canvas")!;
  const area = box.getBoundingClientRect(); // where the widget is in the window
  const width = Math.round(box.clientWidth * devicePixelRatio), height = Math.round(box.clientHeight * devicePixelRatio);
  if (!width || !height) return; // no size yet
  glass ??= makeGlass(canvas);
  // A new size: draw the two card shapes again, where the cards are.
  if (`${width}x${height}` !== drawn) {
    drawn = `${width}x${height}`;
    canvas.width = width;
    canvas.height = height;
    glass.shape((c) => {
      for (const card of box.querySelectorAll("b")) {
        c.beginPath();
        c.roundRect(card.offsetLeft, card.offsetTop, card.offsetWidth, card.offsetHeight, parseFloat(getComputedStyle(card).borderTopLeftRadius) || 14);
        c.fill();
      }
    }, 14); // 14 = how wide the curved rim is
  }
  // Show the part of the desktop that lies behind the widget.
  glass.move(Math.round((window.screenX + area.left) * devicePixelRatio), Math.round((window.screenY + area.top) * devicePixelRatio));
  // A new picture of the desktop, at most every 5 seconds.
  if (Date.now() - taken > 5000) {
    taken = Date.now();
    void glass.shoot();
  }
}

function paint(): void {
  const now = new Date(); // this moment
  const twelve = getSetting("clockFormat") === "12"; // which clock the user picked
  const hour = twelve ? now.getHours() % 12 || 12 : now.getHours(); // 0 reads as 12 on a 12 hour clock
  const cards = box.querySelectorAll("b"); // the two cards
  cards[0].textContent = String(hour).padStart(2, "0"); // always two digits
  cards[1].textContent = String(now.getMinutes()).padStart(2, "0"); // always two digits
  box.querySelector("span")!.textContent = twelve ? (now.getHours() < 12 ? "AM" : "PM") : ""; // only for the 12 hour clock
  paintGlass();
  setTimeout(paintGlass, 450); // once more when the island has finished moving
}
export const flipClockWidget = widget("flipclock", "Flip clock", () => {
  box = el("div", "flip", "<canvas></canvas><span></span><b></b><b></b>");
  drawn = "";
  glass = undefined; // a new box has a new canvas
  // The look button changes data-look: draw at once, not at the next second.
  new MutationObserver(() => requestAnimationFrame(paintGlass)).observe(box, { attributes: true, attributeFilter: ["data-look"] });
  // While the tile is dragged, the glass follows it.
  window.addEventListener("pointermove", () => { if (box.closest(".dragging")) paintGlass(); });
  return box;
}, 1000, paint);
