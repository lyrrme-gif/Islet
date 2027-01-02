// numbers.ts: draws the small numbers of "show numbers" over the screen. Rust (skynumbersrun.rs) decides where they go.

import { listen } from "@tauri-apps/api/event"; // messages from Rust

const badges: HTMLElement[] = []; // the numbers on screen now

// Each place is [x, y, number] in page pixels. An empty list removes them all.
listen<[number, number, number][]>("number-badges", (event) => {
  badges.splice(0).forEach((badge) => badge.remove()); // the old ones go first
  for (const [x, y, number] of event.payload) {
    const badge = document.createElement("div"); // one round label
    badge.className = "number-badge";
    badge.textContent = String(number);
    badge.style.left = `${x}px`; // its middle (the style centres it here)
    badge.style.top = `${y}px`;
    document.body.prepend(badge); // first in the page, so the island is drawn over it
    badges.push(badge);
  }
}).catch(() => {}); // not inside the app (plain browser)
