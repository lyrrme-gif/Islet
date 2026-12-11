// date.ts: the DATE WIDGET of the Home tab. Three sizes: small (1 x 1: the short weekday and the day number), medium (2 x 1: the weekday on top, the day and month under it) and big (2 x 2: a huge day number with the month and year). One box holds all the texts; home.css shows the right ones for the size (home.ts writes the size name on the box as data-size). It only does work while it is on screen.

// Bring in the Widget type, so the checker knows what a Home widget must have.
import type { Widget } from "./widgets";

// The text pieces of the box (found once, in build()).
let weekdayFull: HTMLElement | undefined;
let weekdayShort: HTMLElement | undefined;
let numText: HTMLElement | undefined;
let monthText: HTMLElement | undefined;
let yearText: HTMLElement | undefined;
// What is written right now (all pieces joined). We only write again when it is different.
let last = "";
// The number of the repeating timer (so we can stop it). 0 = no timer is running.
let timer = 0;

// Write today's date into the widget (does nothing when it is the same as before).
function paint(): void {
  // Not built yet: nothing to write.
  if (!weekdayFull || !weekdayShort || !numText || !monthText || !yearText) return;
  // Right now.
  const now = new Date();
  // The pieces: the weekday in full ("Friday") and short ("Fri"), the day number ("11"), the month ("December") and the year ("2026").
  const full = now.toLocaleDateString("en-GB", { weekday: "long" });
  const short = now.toLocaleDateString("en-GB", { weekday: "short" });
  const num = String(now.getDate());
  const month = now.toLocaleDateString("en-GB", { month: "long" });
  const year = String(now.getFullYear());
  // All the pieces together are the "key": the same key means the screen is already right.
  const key = `${full}|${short}|${num}|${month}|${year}`;
  // Same as before: nothing to do.
  if (key === last) return;
  // Remember it and write every piece.
  last = key;
  weekdayFull.textContent = full;
  weekdayShort.textContent = short;
  numText.textContent = num;
  monthText.textContent = month;
  yearText.textContent = year;
}

// The Date widget: its id, its name, its sizes on the Home grid and the functions that build and run it.
export const dateWidget: Widget = {
  // The name for the code (also used in the saved layout, so never change it).
  id: "date",
  // The name people read.
  label: "Date",
  // The three sizes on the Home grid (columns x rows): small 1 x 1 (weekday and day number), medium 2 x 1, big 2 x 2 (a huge day number).
  sizes: [
    { id: "small", cols: 1, rows: 1 },
    { id: "medium", cols: 2, rows: 1 },
    { id: "big", cols: 2, rows: 2 },
  ],
  // Builds the box once.
  build: () => {
    // Make the box.
    const box = document.createElement("div");
    // Its class, so home.css can style it.
    box.className = "wdate";
    // The weekday line (a full and a short text, home.css shows one of them), then the line with the day number and the rest (month and year).
    box.innerHTML = `
      <div class="wdate-weekday"><span class="wdate-wd-full"></span><span class="wdate-wd-short"></span></div>
      <div class="wdate-line"><span class="wdate-num"></span><span class="wdate-rest"><span class="wdate-month"></span><span class="wdate-year"></span></span></div>`;
    // Find the pieces and remember them.
    weekdayFull = box.querySelector<HTMLElement>(".wdate-wd-full") ?? undefined;
    weekdayShort = box.querySelector<HTMLElement>(".wdate-wd-short") ?? undefined;
    numText = box.querySelector<HTMLElement>(".wdate-num") ?? undefined;
    monthText = box.querySelector<HTMLElement>(".wdate-month") ?? undefined;
    yearText = box.querySelector<HTMLElement>(".wdate-year") ?? undefined;
    // Write the date once, so the box is never empty.
    paint();
    // Give the box back to home.ts.
    return box;
  },
  // Called by home.ts: true = on screen (check the date every 30 seconds, because midnight can pass), false = not (stop the timer).
  setActive: (on) => {
    // Always stop an old timer first, so there is never more than one.
    window.clearInterval(timer);
    // 0 = no timer.
    timer = 0;
    // Not on screen: nothing more to do.
    if (!on) return;
    // Show the date at once, then check again every 30 seconds.
    paint();
    timer = window.setInterval(paint, 30000);
  },
};
