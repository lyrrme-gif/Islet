// clock.ts: the Clock tab. For now it is a placeholder (just its name); step T3 fills it with a real clock.

// Bring in the Tab type, so the checker knows what a tab must have.
import type { Tab } from "./tabs";

// The Clock tab: its id, its name, its icon (a ring with two hands, on a 20 x 20 grid) and the function that builds its page.
export const clockTab: Tab = {
  // The name for the code.
  id: "clock",
  // The name people read.
  label: "Clock",
  // The icon: a circle and two hands. "currentColor" means "use the text colour", so the dock can make it white or dim.
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="7.5" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M10 5.8V10l2.8 1.8" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>`,
  // Builds the page. For now: a box with the word "Clock".
  build: () => {
    // Make an empty box.
    const page = document.createElement("div");
    // Put the placeholder text in it.
    page.textContent = "Clock";
    // Give the box back to tabs.ts.
    return page;
  },
};
