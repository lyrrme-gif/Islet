// clock.ts: the two CLOCK WIDGETS of the Home tab: an analog face (2 x 2 cells) and a digital time (2 x 1 cells). They are separate tiles, so the user can place, move or remove each one. They share one animation loop (so two clocks on screen still cost only one), and it only runs while at least one of them is on screen. The look is in clock.css, the settings (time format, seconds) are in Settings > Home.

// Bring in the Widget type, so the checker knows what a Home widget must have.
import type { Widget } from "./widgets";
// Bring in getSetting (read one setting) and onSettingChange (hear when a setting changes) from the settings store.
import { getSetting, onSettingChange } from "../settingsStore";

// The 12 little marks around the face, as SVG text. The marks at 12, 3, 6 and 9 are longer (and drawn thicker by clock.css). Every mark is a short line pointing to the middle, turned by 30 degrees per hour.
const TICKS = Array.from({ length: 12 }, (_, hour) => `<line class="clk-tick${hour % 3 === 0 ? " major" : ""}" x1="0" y1="${hour % 3 === 0 ? -37 : -40}" x2="0" y2="-44" transform="rotate(${hour * 30})"/>`).join("");

// ---- The boxes and moving parts (found once, in build(), then only their text and rotation change) ----
// The box of the analog widget (undefined until it is built).
let analogBox: HTMLElement | undefined;
// The three hands of the analog face.
let hourHand: SVGElement | undefined;
let minuteHand: SVGElement | undefined;
let secondHand: SVGElement | undefined;
// The box of the digital widget (undefined until it is built).
let digitalBox: HTMLElement | undefined;
// The hours and minutes text (for example "23:47").
let hmText: HTMLElement | undefined;
// The seconds text (for example ":09"), hidden when seconds are off.
let secText: HTMLElement | undefined;
// The AM / PM text, hidden in 24-hour mode.
let ampmText: HTMLElement | undefined;
// The date line of the big digital widget (for example "Friday, 11 December").
let dtDateText: HTMLElement | undefined;
// The time and the date beside the face in the BIG analog widget.
let sideTimeText: HTMLElement | undefined;
let sideDateText: HTMLElement | undefined;

// ---- The settings, copied here so painting never has to ask the store 60 times a second ----
// True = 24-hour clock, false = 12-hour clock with AM / PM.
let format24 = true;
// True = show seconds (the digits and the second hand).
let showSeconds = true;

// What the digital text shows right now. We only write a text again when it is different, so the browser does no useless work.
let lastHm = "";
let lastSec = "";
let lastAmpm = "";
// What the date line and the side texts show right now (same idea: write only when different).
let lastDate = "";
let lastSide = "";

// ---- Which widget is on screen, and the one shared loop ----
// True while the analog widget is on screen (the island is open, Home is chosen and the widget is placed).
let analogOn = false;
// The same for the digital widget.
let digitalOn = false;
// The browser's number for the waiting animation frame (so we can cancel it). 0 = the loop is not running.
let frame = 0;
// True once we listen for setting changes (we only want to listen one time).
let listening = false;

// Find one element inside a box by its CSS selector. If it is missing the box was built wrong, so say so clearly.
function find<T extends Element>(box: HTMLElement, selector: string): T {
  // Ask the box for it.
  const element = box.querySelector<T>(selector);
  // Not there: a mistake in the box text, stop with a clear message.
  if (!element) throw new Error(`clock.ts: ${selector} is missing`);
  // Give it back.
  return element;
}

// Write a number with two digits (7 becomes "07").
function two(value: number): string {
  // padStart adds a "0" in front until the text is 2 characters long.
  return String(value).padStart(2, "0");
}

// Copy the clock settings into the variables above and into data-attributes on the boxes (clock.css reads those to show or hide the seconds and AM / PM).
function readSettings(): void {
  // "24" = 24-hour clock, anything else = 12-hour.
  format24 = getSetting("clockFormat") !== "12";
  // "on" = show seconds.
  showSeconds = getSetting("clockSeconds") !== "off";
  // For each box that exists: write whether seconds are shown and which hour format is used.
  for (const box of [analogBox, digitalBox]) {
    // A box that is not built yet is skipped.
    if (!box) continue;
    // Seconds on or off (clock.css hides the second hand and the seconds digits when off).
    box.dataset.seconds = showSeconds ? "on" : "off";
    // 24 or 12 (clock.css hides AM / PM in 24-hour mode).
    box.dataset.format = format24 ? "24" : "12";
  }
  // Forget what is written, so the next paint writes everything again.
  lastHm = lastSec = lastAmpm = lastDate = lastSide = "";
}

// The hours and minutes as text, for example "23:47", in the chosen hour format.
function hmOf(now: Date): string {
  // The hour as shown: 24-hour mode shows 0 to 23 with two digits, 12-hour mode shows 1 to 12 (0 o'clock is 12).
  const hours = now.getHours();
  const shownHour = format24 ? two(hours) : String(hours % 12 || 12);
  // Hours and minutes together.
  return `${shownHour}:${two(now.getMinutes())}`;
}

// The date as text, for example "Friday, 11 December".
function dateOf(now: Date): string {
  // The weekday, a comma, then the day with the month.
  const weekday = now.toLocaleDateString("en-GB", { weekday: "long" });
  const dayMonth = now.toLocaleDateString("en-GB", { day: "numeric", month: "long" });
  return `${weekday}, ${dayMonth}`;
}

// Show the time on the analog face: turn the three hands, and write the time and date that the big size shows beside the face.
function paintAnalog(now: Date): void {
  // Not built yet: nothing to turn.
  if (!hourHand || !minuteHand || !secondHand) return;
  // The side texts: written only when they changed (the time changes once a minute, so this costs nothing most frames).
  if (sideTimeText && sideDateText) {
    // The time and the date together are the "key".
    const hm = hmOf(now);
    const date = dateOf(now);
    const key = `${hm}|${date}`;
    // Changed: write both.
    if (key !== lastSide) {
      lastSide = key;
      sideTimeText.textContent = hm;
      sideDateText.textContent = date;
    }
  }
  // The parts of the time. The milliseconds make the hands move smoothly instead of jumping.
  const hours = now.getHours();
  const minutes = now.getMinutes();
  const seconds = now.getSeconds();
  const millis = now.getMilliseconds();
  // A full turn is 360 degrees: the second hand does 360 in 60 seconds (6 per second), the minute hand 360 in 60 minutes (6 per minute), the hour hand 360 in 12 hours (30 per hour). Adding the smaller unit makes each hand glide.
  secondHand.setAttribute("transform", `rotate(${(seconds + millis / 1000) * 6})`);
  minuteHand.setAttribute("transform", `rotate(${(minutes + seconds / 60) * 6})`);
  hourHand.setAttribute("transform", `rotate(${((hours % 12) + minutes / 60) * 30})`);
}

// Show the time in the digital widget: the digits.
function paintDigital(now: Date): void {
  // Not built yet: nothing to write.
  if (!hmText || !secText || !ampmText) return;
  // The parts of the time.
  const hours = now.getHours();
  // Hours and minutes together, for example "23:47" (in the chosen hour format).
  const hm = hmOf(now);
  // The seconds text, for example ":09".
  const sec = `:${two(now.getSeconds())}`;
  // AM or PM (only used in 12-hour mode).
  const ampm = hours < 12 ? "AM" : "PM";
  // Write each text only when it changed.
  if (hm !== lastHm) hmText.textContent = lastHm = hm;
  if (sec !== lastSec) secText.textContent = lastSec = sec;
  if (ampm !== lastAmpm) ampmText.textContent = lastAmpm = ampm;
  // The date line (only the big size shows it): written only when the day changed.
  if (dtDateText) {
    const date = dateOf(now);
    if (date !== lastDate) dtDateText.textContent = lastDate = date;
  }
}

// One step of the clocks: ask for the next frame first, then paint whatever is on screen. This repeats about 60 times a second, but only while a clock is on screen (see refreshLoop).
function loop(): void {
  // Ask the browser to call this function again before the next screen frame.
  frame = requestAnimationFrame(loop);
  // One "now" for both clocks, so they always agree.
  const now = new Date();
  // Paint the one(s) that are on screen.
  if (analogOn) paintAnalog(now);
  if (digitalOn) paintDigital(now);
}

// Start the loop when a clock is on screen and stop it when none is (so the clocks cost nothing while hidden).
function refreshLoop(): void {
  // At least one clock is on screen.
  if (analogOn || digitalOn) {
    // Start the loop if it is not running (never start a second one).
    if (frame === 0) frame = requestAnimationFrame(loop);
  } else {
    // None is on screen: cancel the waiting frame and remember that nothing runs.
    cancelAnimationFrame(frame);
    // 0 = not running.
    frame = 0;
  }
}

// Listen for changes of the clock settings, one time only.
function listenOnce(): void {
  // Already listening: nothing to do.
  if (listening) return;
  // Remember that we listen now.
  listening = true;
  // When a setting changes (in the settings window) ...
  onSettingChange((id) => {
    // Only the clock settings (their ids start with "clock") matter here.
    if (!id.startsWith("clock")) return;
    // Read them again.
    readSettings();
    // Show the time with the new settings, even if the loop is not running.
    const now = new Date();
    paintAnalog(now);
    paintDigital(now);
  });
}

// The ANALOG clock widget: a round face with a smooth second hand. 2 columns x 2 rows.
export const clockAnalogWidget: Widget = {
  // The name for the code (also used in the saved layout, so never change it).
  id: "clock-analog",
  // The name people read.
  label: "Analog clock",
  // The three sizes on the Home grid (columns x rows): small 1 x 1 (just the face), medium 2 x 2, big 4 x 2 (the face and the time and date beside it).
  sizes: [
    { id: "small", cols: 1, rows: 1 },
    { id: "medium", cols: 2, rows: 2 },
    { id: "big", cols: 4, rows: 2 },
  ],
  // Builds the box once.
  build: () => {
    // Make the box.
    analogBox = document.createElement("div");
    // Its class, so clock.css can style it.
    analogBox.className = "clk-analog";
    // The face is drawn on a grid from -50 to 50 with the middle at 0, so turning a hand around the middle is a simple "rotate".
    analogBox.innerHTML = `
      <svg class="clk-face" viewBox="-50 -50 100 100" aria-hidden="true">
        <circle class="clk-dial" r="48"/>
        ${TICKS}
        <line class="clk-hand clk-hour" x1="0" y1="4" x2="0" y2="-24"/>
        <line class="clk-hand clk-minute" x1="0" y1="5" x2="0" y2="-35"/>
        <line class="clk-hand clk-second" x1="0" y1="10" x2="0" y2="-39"/>
        <circle class="clk-cap" r="3"/>
      </svg>
      <div class="clk-side"><div class="clk-side-time"></div><div class="clk-side-date"></div></div>`;
    // Find the hands and the side texts and remember them.
    hourHand = find(analogBox, ".clk-hour");
    minuteHand = find(analogBox, ".clk-minute");
    secondHand = find(analogBox, ".clk-second");
    sideTimeText = find(analogBox, ".clk-side-time");
    sideDateText = find(analogBox, ".clk-side-date");
    // Listen for setting changes, read the settings and show the time once, so the face is never empty.
    listenOnce();
    readSettings();
    paintAnalog(new Date());
    // Give the box back to home.ts.
    return analogBox;
  },
  // Called by home.ts: true = the widget is on screen (start the loop), false = it is not (stop, so it costs nothing).
  setActive: (on) => {
    // Remember it.
    analogOn = on;
    // Show the time at once when it appears, before the first frame.
    if (on) paintAnalog(new Date());
    // Start or stop the shared loop.
    refreshLoop();
  },
};

// The DIGITAL clock widget: the time in big digits (with seconds and AM / PM when wanted). 2 columns x 1 row.
export const clockDigitalWidget: Widget = {
  // The name for the code (also used in the saved layout, so never change it).
  id: "clock-digital",
  // The name people read.
  label: "Digital clock",
  // The three sizes on the Home grid (columns x rows): small 1 x 1 (hours and minutes only), medium 2 x 1, big 3 x 2 (huge digits and the date under them).
  sizes: [
    { id: "small", cols: 1, rows: 1 },
    { id: "medium", cols: 2, rows: 1 },
    { id: "big", cols: 3, rows: 2 },
  ],
  // Builds the box once.
  build: () => {
    // Make the box.
    digitalBox = document.createElement("div");
    // Its class, so clock.css can style it.
    digitalBox.className = "clk-digital";
    // The content: the time (hours and minutes big, then the seconds and AM / PM small, on one line) and under it the date line (only the big size shows it).
    digitalBox.innerHTML = `<div class="clk-time"><span class="clk-hm"></span><span class="clk-sec"></span><span class="clk-ampm"></span></div><div class="clk-dtdate"></div>`;
    // Find the text parts and remember them.
    hmText = find(digitalBox, ".clk-hm");
    secText = find(digitalBox, ".clk-sec");
    ampmText = find(digitalBox, ".clk-ampm");
    dtDateText = find(digitalBox, ".clk-dtdate");
    // Listen for setting changes, read the settings and show the time once, so the box is never empty.
    listenOnce();
    readSettings();
    paintDigital(new Date());
    // Give the box back to home.ts.
    return digitalBox;
  },
  // Called by home.ts: true = the widget is on screen (start the loop), false = it is not (stop, so it costs nothing).
  setActive: (on) => {
    // Remember it.
    digitalOn = on;
    // Show the time at once when it appears, before the first frame.
    if (on) paintDigital(new Date());
    // Start or stop the shared loop.
    refreshLoop();
  },
};
