// weathertiles.ts: three small weather widgets: Wind, City now, and the next hours.
import { el, widget } from "./islandwidgets"; // the shared widget frame
import { askWeather, formatTemp, getWeatherAll, weatherIcon } from "./weather"; // the weather the app already has
import { getSetting } from "../settingsStore"; // Celsius or Fahrenheit

// Make one tile: "template" is its empty HTML, "fill" writes the weather into it.
function tile(id: string, label: string, template: string, fill: (box: HTMLElement, data: NonNullable<ReturnType<typeof getWeatherAll>>) => void) {
  let box: HTMLElement; // the widget's box
  return widget(id, label, () => (box = el("div", `wt wt-${id}`, template)), 5000, () => {
    askWeather(); // only goes to the internet when the kept answer is old
    const data = getWeatherAll(); // what we have now
    if (data) fill(box, data); // nothing yet: keep the dashes
  });
}
const write = (box: HTMLElement, cls: string, text: string): void => { box.querySelector(cls)!.textContent = text; }; // one piece of text

// Wind speed, on a cream card.
export const windWidget = tile("wind", "Wind", `<svg viewBox="0 0 24 24"><path d="M3 8h11a3 3 0 10-3-3M3 12h16a3 3 0 11-3 3M3 16h7"/></svg><b>--</b>`, (box, data) => {
  const miles = getSetting("weatherUnit") === "F"; // Fahrenheit people read miles
  write(box, "b", data.wind === undefined ? "--" : `${Math.round(miles ? data.wind * 0.621 : data.wind)} ${miles ? "mph" : "km/h"}`);
});

// The city, the temperature now and today's high and low, on a blue card.
export const cityNowWidget = tile("citynow", "City weather", `<span class="wt-city">--</span><div><i></i><b>--</b></div><span class="wt-range"></span>`, (box, data) => {
  write(box, ".wt-city", data.city);
  write(box, "b", formatTemp(data.temp));
  write(box, ".wt-range", `\u2191${formatTemp(data.hi)}  \u2193${formatTemp(data.lo)}`);
  box.querySelector("i")!.innerHTML = weatherIcon(data.kind, data.night); // our own picture, not outside text
});

// The next three hours beside the temperature now, on a salmon card.
export const hoursWidget = tile("hours", "Hourly weather", `<div class="wt-now"><span class="wt-city">--</span><b>--</b><span class="wt-range"></span></div><div class="wt-col"></div><div class="wt-col"></div><div class="wt-col"></div>`, (box, data) => {
  write(box, ".wt-city", data.city);
  write(box, "b", formatTemp(data.temp));
  write(box, ".wt-range", `\u2191${formatTemp(data.hi)} \u2193${formatTemp(data.lo)}`);
  const twelve = getSetting("clockFormat") === "12"; // how hours are written
  box.querySelectorAll(".wt-col").forEach((column, i) => {
    const hour = data.hourly[i]; // one coming hour
    if (!hour) return;
    const name = twelve ? `${hour.hour % 12 || 12}${hour.hour < 12 ? "AM" : "PM"}` : `${hour.hour}:00`;
    column.innerHTML = `<span>${name}</span>${weatherIcon(hour.kind, hour.night)}<span>${formatTemp(hour.temp)}</span>`; // numbers and our own picture
  });
});