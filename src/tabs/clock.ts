// clock.ts: the Clock tab. Left: the time in big digits (with seconds and AM / PM when wanted) and the date. Right: an analog face with a smooth second hand. It only does work while it is on screen (the island is open AND this tab is chosen). Its look is in clock.css, its settings are in the "Tabs" section (settings.ts).

// Bring in the Tab type, so the checker knows what a tab must have.
import type { Tab } from "./tabs";
// Bring in getSetting (read one setting) and onSettingChange (hear when a setting changes) from the settings store.
import { getSetting, onSettingChange } from "../settingsStore";

// The 12 little marks around the face, as SVG text. The marks at 12, 3, 6 and 9 are longer (and drawn thicker by clock.css). Every mark is a short line pointing to the middle, turned by 30 degrees per hour.
const TICKS = Array.from({ length: 12 }, (_, hour) => `<line class="clk-tick${hour % 3 === 0 ? " major" : ""}" x1="0" y1="${hour % 3 === 0 ? -37 : -40}" x2="0" y2="-44" transform="rotate(${hour * 30})"/>`).join("");

// The page's moving parts. They are found once, in build(), and then only their text and rotation change.
// The box of the whole page (we write the settings on it as data-attributes for clock.css).
let page: HTMLElement;
// The hours and minutes text (for example "23:47").
let hmText: HTMLElement;
// The seconds text (for example ":09"), hidden when seconds are off.
let secText: HTMLElement;
// The AM / PM text, hidden in 24-hour mode.
let ampmText: HTMLElement;
// The date text (for example "Thursday 10 December").
let dateText: HTMLElement;
// The three hands of the analog face.
let hourHand: SVGElement;
let minuteHand: SVGElement;
let secondHand: SVGElement;

// The settings, copied here so painting never has to ask the store 60 times a second.
// True = 24-hour clock, false = 12-hour clock with AM / PM.
let format24 = true;
// True = show seconds (the digits and the second hand).
let showSeconds = true;

// What the text shows right now. We only write a text again when it is different, so the browser does no useless work.
let lastHm = "";
let lastSec = "";
let lastAmpm = "";
let lastDate = "";

// The browser's number for the waiting animation frame (so we can cancel it). 0 = the clock is not running.
let frame = 0;

// Find one element inside the page by its CSS selector. If it is missing the page was built wrong, so say so clearly.
function find<T extends Element>(selector: string): T {
  // Ask the page for it.
  const element = page.querySelector<T>(selector);
  // Not there: a mistake in the page text above, stop with a clear message.
  if (!element) throw new Error(`clock.ts: ${selector} is missing in the page`);
  // Give it back.
  return element;
}

// Copy the clock settings into the variables above and into data-attributes on the page (clock.css reads those to show or hide the digits and the face).
function readSettings(): void {
  // "24" = 24-hour clock, anything else = 12-hour.
  format24 = getSetting("clockFormat") !== "12";
  // "on" = show seconds.
  showSeconds = getSetting("clockSeconds") !== "off";
  // Which parts are shown: both, only the digits, or only the face.
  page.dataset.style = String(getSetting("clockStyle") ?? "both");
  // Whether seconds are shown (clock.css hides the second hand and the seconds digits when off).
  page.dataset.seconds = showSeconds ? "on" : "off";
  // Whether the 12-hour AM / PM text is needed.
  page.dataset.format = format24 ? "24" : "12";
  // Forget what is written, so the next paint writes everything again.
  lastHm = lastSec = lastAmpm = lastDate = "";
}

// Write a number with two digits (7 becomes "07").
function two(value: number): string {
  // padStart adds a "0" in front until the text is 2 characters long.
  return String(value).padStart(2, "0");
}

// Show the time of one moment on the page: the digits, the date and the hands.
function paint(now: Date): void {
  // The parts of the time. The milliseconds make the hands move smoothly instead of jumping.
  const hours = now.getHours();
  const minutes = now.getMinutes();
  const seconds = now.getSeconds();
  const millis = now.getMilliseconds();
  // The hour as shown: 24-hour mode shows 0 to 23 with two digits, 12-hour mode shows 1 to 12 (0 o'clock is 12).
  const shownHour = format24 ? two(hours) : String(hours % 12 || 12);
  // Hours and minutes together, for example "23:47".
  const hm = `${shownHour}:${two(minutes)}`;
  // The seconds text, for example ":09".
  const sec = `:${two(seconds)}`;
  // AM or PM (only used in 12-hour mode).
  const ampm = hours < 12 ? "AM" : "PM";
  // The date, for example "Thursday 10 December" (the comma that some systems add is removed).
  const date = now.toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" }).replace(",", "");
  // Write each text only when it changed.
  if (hm !== lastHm) hmText.textContent = lastHm = hm;
  if (sec !== lastSec) secText.textContent = lastSec = sec;
  if (ampm !== lastAmpm) ampmText.textContent = lastAmpm = ampm;
  if (date !== lastDate) dateText.textContent = lastDate = date;
  // Turn the hands. A full turn is 360 degrees: the second hand does 360 in 60 seconds (6 per second), the minute hand 360 in 60 minutes (6 per minute), the hour hand 360 in 12 hours (30 per hour). Adding the smaller unit makes each hand glide.
  secondHand.setAttribute("transform", `rotate(${(seconds + millis / 1000) * 6})`);
  minuteHand.setAttribute("transform", `rotate(${(minutes + seconds / 60) * 6})`);
  hourHand.setAttribute("transform", `rotate(${((hours % 12) + minutes / 60) * 30})`);
}

// One step of the clock: ask for the next frame first, then paint. This repeats about 60 times a second, but only while the clock is running (see setActive).
function loop(): void {
  // Ask the browser to call this function again before the next screen frame.
  frame = requestAnimationFrame(loop);
  // Show the time of this moment.
  paint(new Date());
}

// The Clock tab: its id, its name, its icon (a ring with two hands, on a 20 x 20 grid) and the functions that build and run its page.
export const clockTab: Tab = {
  // The name for the code.
  id: "clock",
  // The name people read.
  label: "Clock",
  // The icon: a circle and two hands. "currentColor" means "use the text colour", so the dock can make it white or dim.
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="7.5" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M10 5.8V10l2.8 1.8" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>`,
  // Builds the page once, at start.
  build: () => {
    // Make the box of the page.
    page = document.createElement("div");
    // Its class, so clock.css can style it.
    page.className = "clk";
    // The content: the digits and the date on the left, the face on the right. The face is drawn on a grid from -50 to 50 with the middle at 0, so turning a hand around the middle is a simple "rotate".
    page.innerHTML = `
      <div class="clk-digital">
        <div class="clk-time"><span class="clk-hm"></span><span class="clk-sec"></span><span class="clk-ampm"></span></div>
        <div class="clk-date"></div>
      </div>
      <svg class="clk-face" viewBox="-50 -50 100 100" aria-hidden="true">
        <circle class="clk-dial" r="48"/>
        ${TICKS}
        <line class="clk-hand clk-hour" x1="0" y1="4" x2="0" y2="-24"/>
        <line class="clk-hand clk-minute" x1="0" y1="5" x2="0" y2="-35"/>
        <line class="clk-hand clk-second" x1="0" y1="10" x2="0" y2="-39"/>
        <circle class="clk-cap" r="3"/>
      </svg>`;
    // Find the moving parts and remember them.
    hmText = find(".clk-hm");
    secText = find(".clk-sec");
    ampmText = find(".clk-ampm");
    dateText = find(".clk-date");
    hourHand = find(".clk-hour");
    minuteHand = find(".clk-minute");
    secondHand = find(".clk-second");
    // Read the settings and show the time once, so the page is never empty.
    readSettings();
    paint(new Date());
    // When a clock setting changes (in the settings window), read the settings again and show the time at once.
    onSettingChange((id) => {
      // Only the clock settings (their ids start with "clock") matter here.
      if (!id.startsWith("clock")) return;
      // Read them again.
      readSettings();
      // Show the time with the new settings, even if the clock is not running.
      paint(new Date());
    });
    // Give the page back to tabs.ts.
    return page;
  },
  // Called by tabs.ts: true = the Clock is on screen (start the clock), false = it is not (stop it, so it costs nothing).
  setActive: (on) => {
    // Start: show the time now, then keep going every frame (but never start a second loop).
    if (on) {
      // Show the current time at once, before the first frame.
      paint(new Date());
      // Start the loop if it is not running.
      if (frame === 0) frame = requestAnimationFrame(loop);
    } else {
      // Stop: cancel the waiting frame and remember that nothing runs.
      cancelAnimationFrame(frame);
      // 0 = not running.
      frame = 0;
    }
  },
};
