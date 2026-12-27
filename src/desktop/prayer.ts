// prayer.ts (desktop): the PRAYER widget. The time and the next prayer on top, the five prayers in a row under it.
import { readPrayers } from "../prayerTimes"; // the times
import { getSetting } from "../settingsStore"; // city and method, to know when to ask again

type Times = Awaited<ReturnType<typeof readPrayers>>; // what readPrayers gives
const SAVED = "islet-desk-prayer"; // the last answer is kept, so the widget is not empty at start or offline
const SUN = '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="5" fill="#ffc83d"/><path stroke="#ffc83d" stroke-width="2" stroke-linecap="round" d="M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.4 1.4M17.600 17.600L19 19M5 19l1.4-1.400M17.600 6.400L19 5"/></svg>'; // day
const MOON = '<svg viewBox="0 0 24 24"><path fill="#cfd8ff" d="M20 15.500A9 9 0 018.500 4a9 9 0 1011.500 11.500z"/></svg>'; // night

export function prayerWidget(card: HTMLElement): void {
  card.innerHTML = '<div class="pray"><header><i></i><b></b><div><span></span><em></em></div></header><ul></ul></div>';
  const [icon, clock, city, left, row] = ["i", "b", "span", "em", "ul"].map((s) => card.querySelector<HTMLElement>(`.pray ${s}`)!); // the parts
  let saved: { key: string; day: string; data: Times } | null = null; // the last answer
  try { saved = JSON.parse(localStorage.getItem(SAVED) ?? "null"); } catch { /* broken: ask again */ }
  let asking = false, again = 0; // a question is running; do not ask before this moment
  const tick = () => {
    const now = Date.now(), day = new Date().toDateString();
    const key = `${getSetting("weatherCity")}|${getSetting("prayerMethod")}`; // a new city or method needs new times
    const data = saved?.key === key ? saved.data : null; // only times of this city
    const next = data?.shown.find((p) => p.at > now); // the first still to come
    if ((!next || saved!.day !== day) && !asking && now >= again) { // old or missing: ask
      asking = true;
      void readPrayers()
        .then((fresh) => { saved = { key, day, data: fresh }; localStorage.setItem(SAVED, JSON.stringify(saved)); })
        .catch((e) => console.warn("prayer widget", e))
        .finally(() => { asking = false; again = Date.now() + 60_000; }); // at most once a minute
    }
    const time = new Date().toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
    clock.textContent = time;
    const sunny = data ? now >= data.today[0].at && now < data.today[3].at : true; // Fajr to Maghrib
    if (icon.dataset.sun !== String(sunny)) { icon.dataset.sun = String(sunny); icon.innerHTML = sunny ? SUN : MOON; }
    city.textContent = data?.name ?? "Prayer times"; // plain text: it comes from the internet
    const minutes = next ? Math.ceil((next.at - now) / 60_000) : 0; // how long is left
    left.textContent = next ? `${next.name} in ${minutes >= 60 ? `${Math.floor(minutes / 60)} h ` : ""}${minutes % 60} min` : asking ? "Loading..." : "No times (offline?)";
    const cells = (data?.shown ?? []).map((p) => { // one column per prayer
      const li = document.createElement("li"), name = document.createElement("span"), at = document.createElement("b");
      name.textContent = p.name; at.textContent = p.text; li.append(name, at);
      if (p === next) li.className = "next"; // the coming one is lit
      return li;
    });
    row.replaceChildren(...cells);
    card.classList.toggle("soon", !!next && next.at - now <= 600_000 && getSetting("deskPrayerGlow") === "on"); // the last 10 minutes: the coming prayer glows
  };
  tick();
  window.setInterval(tick, 1000);
}
