// islandwidgets.ts: the Prayer Home widget, and the small frame other widgets are made with.
// What a widget is.
import type { Widget } from "./widgets";
import { readPrayers } from "../engineTools/prayer"; // where the prayer times come from
import { getSetting } from "../settingsStore"; // the city and the method

// One element with a class and some HTML of our own (never text from outside).
export function el(tag: string, cls: string, html = ""): HTMLElement {
  const made = document.createElement(tag);
  made.className = cls;
  made.innerHTML = html;
  return made;
}
// The three sizes all of these have, and a timer that only runs while Home is on screen.
export function widget(id: string, label: string, build: () => HTMLElement, every: number, beat: () => void): Widget {
  let timer = 0;
  return {
    id,
    label,
    build,
    sizes: [{ id: "small", cols: 1, rows: 1 }, { id: "medium", cols: 2, rows: 1 }, { id: "big", cols: 2, rows: 2 }],
    limits: { minCols: 1, minRows: 1, maxCols: 3, maxRows: 2 },
    setActive: (on) => {
      clearInterval(timer);
      if (!on) return;
      beat();
      timer = window.setInterval(beat, every);
    },
  };
}

// ---- Prayer: the countdown to the next one over a line of the day, like its island card ----
let prayerBox: HTMLElement;
let prayers: Awaited<ReturnType<typeof readPrayers>> | null = null;
// Which settings the kept times were read with, when we last asked, and whether we are asking now.
let prayerFor = "";
let prayerAsked = 0;
let prayerBusy = false;
// Draw from the kept times; read them again when they are old or the settings changed.
function paintPrayer(): void {
  const wanted = `${getSetting("weatherCity")}|${getSetting("prayerMethod")}`;
  const old = !prayers || prayers.next.at <= Date.now() || wanted !== prayerFor;
  // Not more than once a minute for the same settings, so no connection does not mean a flood.
  if (old && !prayerBusy && (wanted !== prayerFor || Date.now() - prayerAsked > 60_000)) {
    prayerBusy = true;
    prayerAsked = Date.now();
    prayerFor = wanted;
    void readPrayers().then((read) => { prayers = read; }).catch(() => { prayers = null; }).finally(() => { prayerBusy = false; paintPrayer(); });
  }
  const find = (cls: string): HTMLElement => prayerBox.querySelector<HTMLElement>(cls)!;
  if (!prayers) {
    prayerBox.dataset.state = "empty"; // no name yet
    find(".wwx-temp").textContent = "\u2026";
    find(".wwx-city").textContent = prayerBusy ? "Getting the times" : "No times yet";
    return;
  }
  const { shown, next } = prayers;
  const at = shown.findIndex((p) => p.name === next.name);
  const seconds = Math.max(0, Math.round((next.at - Date.now()) / 1000));
  const hours = Math.floor(seconds / 3600);
  prayerBox.dataset.state = "ok"; // there are times
  prayerBox.dataset.night = String(at === 0 || at === 4); // waiting for Fajr or Isha: it is dark outside, so the moon
  find(".wwx-day").textContent = next.name; // where the weather says "Day"
  find(".wwx-temp").textContent = hours ? `${hours}h ${Math.floor(seconds / 60) % 60}m` : `${Math.floor(seconds / 60)} min`; // the time left, where the degrees are
  find(".wwx-cond").textContent = next.text; // the clock time of the prayer
}
// It is drawn like the Weather widget (weather.css), and has the same sizes.
export const prayerWidget: Widget = {
  ...widget("prayer", "Prayer", () => (prayerBox = el("div", "wwx wpr", `<i class="wwx-sun"></i><i class="wwx-hill"></i><div class="wwx-day"></div><div class="wwx-temp"></div><div class="wwx-cond"></div><div class="wwx-city"></div>`)), 1000, () => paintPrayer()),
  sizes: [{ id: "small", cols: 1, rows: 1 }, { id: "medium", cols: 2, rows: 2 }, { id: "big", cols: 3, rows: 2 }],
};

