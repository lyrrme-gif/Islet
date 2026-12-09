// idle.ts: fills the idle-full look (clock icon, date, battery ring) with REAL data: today's date, the real time on the clock hands, the real battery level.

// The shape of the battery object the browser gives us (TypeScript does not know it yet, so we describe only the parts we use).
type BatteryInfo = {
  // The charge as a number from 0 (empty) to 1 (full).
  level: number;
  // Lets us ask the browser to tell us when the level changes.
  addEventListener: (type: string, listener: () => void) => void;
};

// Turn a line (a clock hand) around the middle of the clock picture (10, 10) by a number of degrees. 0 degrees = pointing up (12 o'clock).
function turnHand(hand: Element, degrees: number): void {
  // The SVG attribute "transform" with rotate(angle centreX centreY) spins the line around the point (10, 10).
  hand.setAttribute("transform", `rotate(${degrees} 10 10)`);
}

// Write the real date and put the clock hands on the real time. Safe to call any time.
function updateClockAndDate(dateBox: Element, hourHand: Element, minuteHand: Element): void {
  // Ask the computer for the current moment.
  const now = new Date();
  // Write the date like "Wed 9 Dec" (en-GB order: weekday, day number, month) into the middle box.
  dateBox.textContent = now.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" }).replace(",", "");
  // The minute hand: 60 minutes = 360 degrees, so 6 degrees per minute.
  const minuteDegrees = now.getMinutes() * 6;
  // The hour hand: 12 hours = 360 degrees, so 30 degrees per hour. "% 12" turns 13:00 into 1:00 (a clock has only 12). Plus half a degree per minute so it creeps between the numbers like a real clock.
  const hourDegrees = (now.getHours() % 12) * 30 + now.getMinutes() * 0.5;
  // Turn the minute hand.
  turnHand(minuteHand, minuteDegrees);
  // Turn the hour hand.
  turnHand(hourHand, hourDegrees);
}

// Set the battery ring to a level between 0 and 1.
function showBattery(arc: Element, level: number): void {
  // The ring counts as 100 (pathLength="100" in index.html), so "level x 100" is how much of it is drawn. Math.round makes it a whole number.
  const percent = Math.round(level * 100);
  // stroke-dasharray "drawn gap": draw `percent` of the ring, then a gap of 100 (bigger than the rest, so nothing else is drawn).
  arc.setAttribute("stroke-dasharray", `${percent} 100`);
}

// Start everything: call this once when the page loads.
export function initIdle(): void {
  // Find the date text box in the idle row.
  const dateBox = document.querySelector("#idle-date");
  // Find the short (hour) hand.
  const hourHand = document.querySelector("#idle-hour");
  // Find the long (minute) hand.
  const minuteHand = document.querySelector("#idle-minute");
  // Find the bright battery arc (the circle with class "level").
  const batteryArc = document.querySelector("#idle-battery .level");
  // Find the whole battery picture, so we can hide it if there is no battery information.
  const batteryIcon = document.querySelector<SVGElement>("#idle-battery");

  // If any part is missing, index.html is wrong, so stop with a clear message.
  if (!dateBox || !hourHand || !minuteHand || !batteryArc || !batteryIcon) throw new Error("Idle parts not found in index.html");

  // Draw the clock and date once right now.
  updateClockAndDate(dateBox, hourHand, minuteHand);

  // A function that waits until the next full minute, updates, and then waits again (the hands only change once a minute, so we do not need to run every second).
  const scheduleNextMinute = (): void => {
    // Ask the computer for the current moment.
    const now = new Date();
    // How many milliseconds are left until the next minute starts (+ 50 so we land just after the change, not just before it).
    const wait = 60000 - (now.getSeconds() * 1000 + now.getMilliseconds()) + 50;
    // After that wait, run this block once.
    window.setTimeout(() => {
      // Update the date and the hands.
      updateClockAndDate(dateBox, hourHand, minuteHand);
      // Plan the next update (this repeats forever, one minute apart).
      scheduleNextMinute();
    }, wait);
  };
  // Start the minute-by-minute updating.
  scheduleNextMinute();

  // The battery function is only in some browsers (WebView2 is Chromium, like Chrome, so it should be there). We look for it by hand because TypeScript does not know it.
  const getBattery = (navigator as unknown as { getBattery?: () => Promise<BatteryInfo> }).getBattery;
  // If this browser has no battery information, hide the ring (visibility keeps its space, so the date does not jump) and stop.
  if (!getBattery) {
    // Hide the ring but keep the layout.
    batteryIcon.style.visibility = "hidden";
    // Say why in the console for the developer.
    console.warn("idle: navigator.getBattery does not exist here, battery ring hidden");
    // Nothing more to do for the battery.
    return;
  }
  // Ask the browser for the battery (it answers later, so we get a "promise" and use .then when it arrives). call() keeps "this" pointing at navigator, which getBattery needs.
  getBattery.call(navigator).then((battery) => {
    // Show the level right away.
    showBattery(batteryArc, battery.level);
    // And every time the browser says the level changed, show the new level.
    battery.addEventListener("levelchange", () => showBattery(batteryArc, battery.level));
  }).catch(() => {
    // If the browser refuses (for example no battery on a desktop PC), hide the ring instead of showing a wrong value.
    batteryIcon.style.visibility = "hidden";
  });
}
