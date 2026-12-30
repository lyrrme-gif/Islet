// forecast.ts: the FORECAST Home widget: the temperature now, today's high and low, a sun (or moon), and the weather every four hours.
import type { Widget } from "./widgets"; // what a widget is
import { askWeather, formatTemp, getWeatherAll, onWeather, weatherIcon } from "./weather"; // the same weather the Weather widget uses

let box: HTMLElement; // the widget's box
let timer = 0; // asks again once a minute

// A temperature with a plus sign above zero, like the user's picture.
const signed = (celsius: number): string => (parseInt(formatTemp(celsius), 10) > 0 ? "+" : "") + formatTemp(celsius);

// Write the newest weather into the box.
function paint(): void {
  const data = getWeatherAll(); // null = nothing yet
  box.dataset.night = String(!!data?.night); // the sun becomes a moon
  box.querySelector(".fc-temp")!.textContent = data ? signed(data.temp) : "--\u00b0";
  box.querySelector(".fc-range")!.textContent = data ? `H: ${signed(data.hi)}  L: ${signed(data.lo)}` : "Waiting for weather";
  // Five columns; the square size shows the first three (forecast.css).
  box.querySelector(".fc-hours")!.replaceChildren(...(data?.later ?? []).map((h) => {
    const column = document.createElement("div"); // picture, time, temperature
    column.innerHTML = `${weatherIcon(h.kind, h.night)}<b>${String(h.hour).padStart(2, "0")}:00</b><span>${signed(h.temp)}</span>`;
    return column;
  }));
}

export const forecastWidget: Widget = {
  id: "forecast", // saved in the layout, never change
  label: "Forecast",
  sizes: [{ id: "small", cols: 2, rows: 2 }, { id: "medium", cols: 3, rows: 2 }, { id: "big", cols: 4, rows: 2 }], // square, wider, widest
  limits: { minCols: 2, minRows: 2, maxCols: 4, maxRows: 2 },
  build: () => {
    box = document.createElement("div");
    box.className = "fc";
    box.innerHTML = `<div class="fc-temp"></div><div class="fc-range"></div><i class="fc-sun"></i><div class="fc-hours"></div>`;
    onWeather(paint); // new weather arrived
    paint();
    return box;
  },
  // On screen: draw, ask for fresh weather and keep asking. Off screen: nothing runs.
  setActive: (on) => {
    clearInterval(timer);
    if (!on) return;
    paint(); // the size may have changed
    askWeather();
    timer = window.setInterval(() => { askWeather(); paint(); }, 60_000);
  },
};
