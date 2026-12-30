// flipclock.ts: the FLIP CLOCK widget: the hour and the minute on two light cards.
import { el, widget } from "./islandwidgets"; // the shared widget frame
import { getSetting } from "../settingsStore"; // 12 or 24 hour clock

let box: HTMLElement; // the widget's box
function paint(): void {
  const now = new Date(); // this moment
  const twelve = getSetting("clockFormat") === "12"; // which clock the user picked
  const hour = twelve ? now.getHours() % 12 || 12 : now.getHours(); // 0 reads as 12 on a 12 hour clock
  const cards = box.querySelectorAll("b"); // the two cards
  cards[0].textContent = String(hour).padStart(2, "0"); // always two digits
  cards[1].textContent = String(now.getMinutes()).padStart(2, "0"); // always two digits
  box.querySelector("span")!.textContent = twelve ? (now.getHours() < 12 ? "AM" : "PM") : ""; // only for the 12 hour clock
}
export const flipClockWidget = widget("flipclock", "Flip clock", () => (box = el("div", "flip", "<span></span><b></b><b></b>")), 1000, paint);