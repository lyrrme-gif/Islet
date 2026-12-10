// timer.ts: the Timer tab. For now it is a placeholder (just its name); step T4 fills it with a real timer.

// Bring in the Tab type, so the checker knows what a tab must have.
import type { Tab } from "./tabs";

// The Timer tab: its id, its name, its icon (a stopwatch, on a 20 x 20 grid) and the function that builds its page.
export const timerTab: Tab = {
  // The name for the code.
  id: "timer",
  // The name people read.
  label: "Timer",
  // The icon: a stopwatch (a circle with a small button on top and one hand). "currentColor" means "use the text colour".
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="11.2" r="6.4" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M8 2.6h4M10 2.6v2.2M10 8v3.4l2 1.2" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>`,
  // Builds the page. For now: a box with the word "Timer".
  build: () => {
    // Make an empty box.
    const page = document.createElement("div");
    // Put the placeholder text in it.
    page.textContent = "Timer";
    // Give the box back to tabs.ts.
    return page;
  },
};
