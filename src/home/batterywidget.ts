// batterywidget.ts: the BATTERY WIDGET of the Home tab: "This PC", a bar and the percent. The numbers come from the browser's Battery API (the same one the idle pill uses). The look is in batterywidget.css.

// The type every Home widget has.
import type { Widget } from "./widgets";

// What we read from the browser's battery object.
type Battery = EventTarget & { level: number; charging: boolean };

// The box (undefined until built).
let box: HTMLElement | undefined;
// The battery, once the browser handed it over (null = this PC has none or cannot say).
let battery: Battery | null = null;

// Write the level into the box.
function paint(): void {
  // Not built yet.
  if (!box) return;
  // The whole percent, or nothing known.
  const percent = battery ? Math.round(battery.level * 100) : null;
  box.querySelector(".wbt-pct")!.textContent = percent === null ? "--" : `${percent}%`;
  box.querySelector(".wbt-state")!.textContent = !battery ? "No battery info" : battery.charging ? (percent === 100 ? "Plugged in" : "Charging") : "On battery";
  box.querySelector<HTMLElement>(".wbt-fill")!.style.width = `${percent ?? 0}%`;
  // The colour: green while charging, red when low.
  box.dataset.state = battery?.charging ? "charging" : percent !== null && percent <= 20 ? "low" : "normal";
}

// Ask the browser for the battery and follow its changes.
function watch(): void {
  const get = (navigator as unknown as { getBattery?: () => Promise<Battery> }).getBattery;
  // No such thing here: the box says so.
  if (!get) return;
  get.call(navigator).then((found) => {
    battery = found;
    found.addEventListener("levelchange", paint);
    found.addEventListener("chargingchange", paint);
    paint();
  }).catch(() => {
    // Refused: keep "No battery info".
  });
}

// The widget.
export const batteryWidget: Widget = {
  // The name for the code (saved in the layout).
  id: "battery",
  // The name people read.
  label: "Battery",
  // Small = percent and bar, medium = with the name, big = more room.
  sizes: [
    { id: "small", cols: 1, rows: 1 },
    { id: "medium", cols: 2, rows: 1 },
    { id: "big", cols: 2, rows: 2 },
  ],
  // From one cell to 3 x 2 cells.
  limits: { minCols: 1, minRows: 1, maxCols: 3, maxRows: 2 },
  // Builds the box once.
  build: () => {
    box = document.createElement("div");
    box.className = "wbt";
    // Name and percent on one line, the bar, then the state.
    box.innerHTML = `<div class="wbt-line"><span class="wbt-name">This PC</span><span class="wbt-pct"></span></div><div class="wbt-bar"><b class="wbt-fill"></b></div><div class="wbt-state"></div>`;
    paint();
    watch();
    return box;
  },
};
