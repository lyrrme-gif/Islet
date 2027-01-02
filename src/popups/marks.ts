// marks.ts: draws the labels, boxes and lines of a screen task over the screen. Rust (skyrun.rs) sends them.

import { listen } from "@tauri-apps/api/event"; // messages from Rust

const marks: HTMLElement[] = []; // what is drawn now
let timer = 0; // removes them after a while

// One mark: its kind, place and size in page pixels, and its words ("" = none).
listen<[string, number, number, number, number, string]>("screen-mark", (event) => {
  const [kind, x, y, w, h, words] = event.payload;
  const mark = document.createElement("div"); // the label, the box or the line
  mark.className = `screen-mark screen-mark-${kind}`;
  mark.style.left = `${x}px`; // where it starts
  mark.style.top = `${y}px`;
  if (kind === "box") {
    mark.style.width = `${w}px`; // as large as asked
    mark.style.height = `${h}px`;
  } else if (kind === "line") {
    mark.style.width = `${Math.hypot(w, h)}px`; // from the start point to the end point
    mark.style.transform = `rotate(${Math.atan2(h, w)}rad)`; // turned towards the end point
  }
  if (words) {
    const text = document.createElement("span"); // the words, always upright
    text.textContent = words;
    if (kind === "line") text.style.transform = `rotate(${-Math.atan2(h, w)}rad)`; // turned back
    mark.append(text);
  }
  document.body.prepend(mark); // first in the page, so the island is drawn over it
  marks.push(mark);
  clearTimeout(timer); // the newest mark restarts the wait
  timer = window.setTimeout(() => marks.splice(0).forEach((old) => old.remove()), 7000); // Opensky's 7 seconds
}).catch(() => {}); // not inside the app (plain browser)
