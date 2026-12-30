// flipclock.ts: the FLIP CLOCK widget: the hour and the minute on two cards. In the GLASS look a sheet of Islet's liquid glass lies over the clock.
import { el, widget } from "./islandwidgets"; // the shared widget frame
import { getSetting } from "../settingsStore"; // 12 or 24 hour clock
import { makeGlass } from "../desktop/glass"; // the same glass as Islet's Glass theme

let box: HTMLElement; // the widget's box
let glass: ReturnType<typeof makeGlass> | undefined; // the glass drawer, made when first needed
let drawn = ""; // what the glass shows now, so it is only drawn again when something changed

// GLASS look: take a picture of the clock as it normally looks, and lay a sheet of glass over that picture.
function paintGlass(): void {
  if (box.dataset.look !== "glass" || !box.isConnected) return; // another look, or not on screen
  const width = Math.round(box.clientWidth * devicePixelRatio), height = Math.round(box.clientHeight * devicePixelRatio);
  const cards = [...box.querySelectorAll("b")];
  if (!width || !height || !cards[0].offsetWidth) return; // no size yet
  const half = box.querySelector("span")!.textContent ?? ""; // AM, PM or nothing
  const now = `${width}x${height}|${cards.map((card) => card.textContent).join(":")}${half}`;
  if (now === drawn) return; // nothing changed
  drawn = now;
  const canvas = box.querySelector("canvas")!;
  canvas.width = width;
  canvas.height = height;

  // 1. The picture: the two white cards with their fold line and black numbers, on the dark grey body of the pane.
  const picture = document.createElement("canvas");
  picture.width = width;
  picture.height = height;
  const pen = picture.getContext("2d")!;
  pen.scale(devicePixelRatio, devicePixelRatio);
  pen.fillStyle = "#2b2e35";
  pen.fillRect(0, 0, box.clientWidth, box.clientHeight);
  const radius = parseFloat(getComputedStyle(cards[0]).borderTopLeftRadius) || 14;
  for (const card of cards) {
    const { offsetLeft: x, offsetTop: y, offsetWidth: w, offsetHeight: h } = card;
    const paper = pen.createLinearGradient(0, y, 0, y + h); // the same colours as flipclock.css
    paper.addColorStop(0, "#f4f4f2");
    paper.addColorStop(0.492, "#f4f4f2");
    paper.addColorStop(0.492, "#c9c9c6"); // the fold line
    paper.addColorStop(0.508, "#c9c9c6");
    paper.addColorStop(0.508, "#fff");
    pen.fillStyle = paper;
    pen.beginPath();
    pen.roundRect(x, y, w, h, radius);
    pen.fill();
    const style = getComputedStyle(card);
    pen.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
    pen.textAlign = "center";
    pen.textBaseline = "middle";
    pen.fillStyle = "#111";
    pen.fillText(card.textContent ?? "", x + w / 2, y + h / 2);
  }
  pen.font = "700 11px system-ui";
  pen.textAlign = "left";
  pen.fillStyle = "#555";
  pen.fillText(half, cards[0].offsetLeft + 6, cards[0].offsetTop + 9);

  // 2. The sheet of glass: one rounded pane, a little bigger than the two cards together.
  const spare = 11; // how far the pane reaches past the cards
  const left = cards[0].offsetLeft - spare, top = cards[0].offsetTop - spare;
  const wide = cards[1].offsetLeft + cards[1].offsetWidth + spare - left, tall = cards[0].offsetHeight + spare * 2;
  glass ??= makeGlass(canvas);
  glass.still(picture, 6, 0.7); // a gentle bend and hardly any blur, so the numbers stay readable
  glass.shape((c) => { c.beginPath(); c.roundRect(left, top, wide, tall, radius + spare); c.fill(); }, 16); // 16 = how wide the curved rim is
  // The shine on the pane (flipclock.css), in the same place.
  Object.assign(box.querySelector("i")!.style, { left: `${left}px`, top: `${top}px`, width: `${wide}px`, height: `${tall}px`, borderRadius: `${radius + spare}px` });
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
  setTimeout(paintGlass, 450); // once more when the island has finished moving (the size is known then)
}
export const flipClockWidget = widget("flipclock", "Flip clock", () => {
  box = el("div", "flip", "<canvas></canvas><i></i><span></span><b></b><b></b>");
  drawn = "";
  glass = undefined; // a new box has a new canvas
  // The look button changes data-look: draw at once, not at the next second.
  new MutationObserver(() => requestAnimationFrame(paintGlass)).observe(box, { attributes: true, attributeFilter: ["data-look"] });
  return box;
}, 1000, paint);
