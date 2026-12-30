// monthdots.ts: the MONTH DOTS Home widget. One dot for every day of this month, seven in a row: days that are over are dim, today and the days to come are bright. Under them the month's name and how many days are left.
import type { Widget } from "./widgets"; // what a widget is

let box: HTMLElement; // the widget's box
let timer = 0; // looks for a new day once a minute

// Draw the dots and the two words.
function paint(): void {
  const now = new Date(); // this moment
  const today = now.getDate(); // day of the month
  const days = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate(); // how many days the month has
  const left = days - today; // days after today
  // One dot per day; "gone" marks the days before today, "today" marks today.
  box.querySelector(".mdots-grid")!.innerHTML = Array.from({ length: days }, (_, i) => `<i${i + 1 < today ? ' class="gone"' : i + 1 === today ? ' class="today"' : ""}></i>`).join("");
  box.querySelector("b")!.textContent = now.toLocaleDateString("en", { month: "long" });
  box.querySelector("span")!.textContent = `${left} ${left === 1 ? "day" : "days"} left`;
}

export const monthDotsWidget: Widget = {
  id: "monthdots", // saved in the layout, never change
  label: "Month dots",
  // small = only the dots, medium and big = dots and words.
  sizes: [{ id: "small", cols: 1, rows: 1 }, { id: "medium", cols: 2, rows: 2 }, { id: "big", cols: 3, rows: 2 }],
  limits: { minCols: 1, minRows: 1, maxCols: 3, maxRows: 2 },
  build: () => {
    box = document.createElement("div");
    box.className = "mdots";
    box.innerHTML = `<div class="mdots-grid"></div><div class="mdots-words"><b></b><span></span></div>`;
    paint();
    return box;
  },
  // On screen: draw now and once a minute. Off screen: nothing runs.
  setActive: (on) => {
    clearInterval(timer);
    if (!on) return;
    paint();
    timer = window.setInterval(paint, 60_000);
  },
};