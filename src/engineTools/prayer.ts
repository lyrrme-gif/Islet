// prayer.ts (engine tools): PRAYER TIMES with a countdown to the next one. Times come from api.aladhan.com (free, no key) for the city in Settings > Home, or the place of the internet address.

// Register the tool.
import { registerEngineAction } from "../engineActions";
// The settings.
import { getSetting } from "../settingsStore";
// The view on the island.
import { viewsOn, showPrayer } from "./views";

// The five prayers, in order.
const NAMES = ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"];

// Ask a web address for its answer; give up after 7 seconds.
async function getJson<T>(url: string): Promise<T> {
  const response = await fetch(url, { signal: AbortSignal.timeout(7000) });
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  return (await response.json()) as T;
}

// Where we are: latitude, longitude and the name to show.
export async function place(): Promise<{ lat: number; lon: number; name: string }> {
  const city = String(getSetting("weatherCity") ?? "").trim();
  if (city) {
    const g = await getJson<{ results?: { latitude: number; longitude: number; name: string }[] }>(`https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(city)}&count=1`);
    if (!g.results?.length) throw new Error("city not found");
    return { lat: g.results[0].latitude, lon: g.results[0].longitude, name: g.results[0].name };
  }
  const g = await getJson<{ latitude: number; longitude: number; city?: string }>("https://ipwho.is/");
  return { lat: g.latitude, lon: g.longitude, name: g.city || "your area" };
}

// The five times of one day. "text" is the city's own clock; "at" is the real moment, so the countdown is right even for a city in another time zone.
async function timesOf(day: Date, lat: number, lon: number): Promise<{ name: string; text: string; at: number }[]> {
  const date = `${day.getDate()}-${day.getMonth() + 1}-${day.getFullYear()}`;
  // "auto" lets the service pick the method used near the place.
  const method = getSetting("prayerMethod");
  const extra = method === "auto" ? "" : `&method=${method}`;
  const d = await getJson<{ data: { timings: Record<string, string> } }>(`https://api.aladhan.com/v1/timings/${date}?latitude=${lat}&longitude=${lon}&iso8601=true${extra}`);
  return NAMES.map((name) => {
    // A full moment with its offset, for example 2026-12-22T07:03:00+01:00.
    const moment = d.data.timings[name];
    // Characters 11 to 16 are the hours and minutes.
    return { name, text: moment.slice(11, 16), at: Date.parse(moment) };
  });
}

// The city, the five times to draw, today's times and the next prayer. The voice tool and the Home widget both use this.
export async function readPrayers() {
  const { lat, lon, name } = await place();
  const now = Date.now();
  const today = await timesOf(new Date(), lat, lon);
  // The times drawn: today's, or tomorrow's once Isha has passed (so the row and the countdown agree).
  let shown = today;
  if (!today.some((p) => p.at > now)) shown = await timesOf(new Date(now + 86_400_000), lat, lon);
  // The first one still to come.
  const next = shown.find((p) => p.at > now) ?? shown[0];
  return { name, today, shown, next };
}

registerEngineAction("prayer_times", async () => {
  try {
    const { name, today, shown, next } = await readPrayers();
    if (viewsOn()) showPrayer(name, shown, next);
    const left = Math.ceil((next.at - Date.now()) / 60_000);
    return { ok: true, text: `Next is ${next.name} at ${next.text}, in ${Math.floor(left / 60)} h ${left % 60} min (${name}). Today: ${today.map((p) => `${p.name} ${p.text}`).join(", ")}.` };
  } catch (error) {
    return { ok: false, text: `I could not get the prayer times: ${error instanceof Error ? error.message : String(error)}` };
  }
});
