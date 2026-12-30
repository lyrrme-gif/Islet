import { widget } from "./islandwidgets"; // the shared widget frame
// date.ts: the DATE Home widget: the short weekday and the month over a big day number. The look is in home.css (.wdate).

// The two text pieces of the box (found once, in buildDate()).
let weekdayText: HTMLElement | undefined;
let numText: HTMLElement | undefined;
// What is written right now (weekday and number joined). We only write again when it is different.
let last = "";

// Write today's weekday and day number (does nothing when it is the same as before).
export function paintDate(): void {
  // Not built yet: nothing to write.
  if (!weekdayText || !numText) return;
  // Right now.
  const now = new Date();
  // The short weekday ("Fri") and the day number ("11").
  const weekday = now.toLocaleDateString("en-GB", { weekday: "short" });
  const num = String(now.getDate());
  // Both together are the "key": the same key means the screen is already right.
  const month = now.toLocaleDateString("en-GB", { month: "short" }); // "Dec"
  const key = `${weekday}|${month}|${num}`;
  if (key === last) return;
  // Remember it and write both pieces.
  last = key;
  weekdayText.innerHTML = `<b>${weekday}</b> ${month}`; // the weekday gets its own colour
  numText.textContent = num;
}

// Builds the date box once and gives it back (calendar.ts puts it inside the calendar).
export function buildDate(): HTMLElement {
  // Make the box.
  const box = document.createElement("div");
  // Its class, so home.css can style it.
  box.className = "wdate";
  // The weekday line on top, then the line with the day number.
  box.innerHTML = `<div class="wdate-weekday"></div><div class="wdate-line"><span class="wdate-num"></span></div>`;
  // Find the pieces and remember them.
  weekdayText = box.querySelector<HTMLElement>(".wdate-weekday") ?? undefined;
  numText = box.querySelector<HTMLElement>(".wdate-num") ?? undefined;
  // Write the date once, so the box is never empty.
  paintDate();
  // Give the box back.
  return box;
}

// The Date widget (the same frame as the other simple widgets: a timer that runs only while Home is on screen).
export const dateWidget = widget("date", "Date", buildDate, 30_000, paintDate);