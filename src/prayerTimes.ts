// prayerTimes.ts: PRAYER TIMES from api.aladhan.com (free, no key) for the city in Settings > Home, or the place of the internet address. Shared by the island and the desktop prayer widget.
import { getSetting } from "./settingsStore"; // the city and the calculation method

export type Prayer = { name: string; text: string; at: number }; // one prayer: its name, the city's clock time, the real moment
const NAMES = ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"]; // the five prayers, in order

// Ask a web address for its answer; give up after 7 seconds.
async function getJson<T>(url: string): Promise<T> {
  const response = await fetch(url, { signal: AbortSignal.timeout(7000) }); // ask
  if (!response.ok) throw new Error(`HTTP ${response.status}`); // the service said no
  return (await response.json()) as T; // the answer as an object
}

// Where we are: latitude, longitude and the name to show.
export async function place(): Promise<{ lat: number; lon: number; name: string }> {
  const city = String(getSetting("weatherCity") ?? "").trim(); // the city typed in Settings
  if (city) {
    const g = await getJson<{ results?: { latitude: number; longitude: number; name: string }[] }>(`https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(city)}&count=1`); // find it on the map
    if (!g.results?.length) throw new Error("city not found");
    return { lat: g.results[0].latitude, lon: g.results[0].longitude, name: g.results[0].name };
  }
  const g = await getJson<{ latitude: number; longitude: number; city?: string }>("https://ipwho.is/"); // no city: guess from the internet address
  return { lat: g.latitude, lon: g.longitude, name: g.city || "your area" };
}

// The five times of one day. "text" is the city's own clock; "at" is the real moment, so the countdown is right even for a city in another time zone.
async function timesOf(day: Date, lat: number, lon: number): Promise<Prayer[]> {
  const date = `${day.getDate()}-${day.getMonth() + 1}-${day.getFullYear()}`; // the service wants day-month-year
  const method = getSetting("prayerMethod"); // whose calculation
  const extra = method === "auto" ? "" : `&method=${method}`; // "auto" lets the service pick the one used near the place
  const d = await getJson<{ data: { timings: Record<string, string> } }>(`https://api.aladhan.com/v1/timings/${date}?latitude=${lat}&longitude=${lon}&iso8601=true${extra}`);
  return NAMES.map((name) => {
    const moment = d.data.timings[name]; // a full moment with its offset, for example 2026-12-22T07:03:00+01:00
    return { name, text: moment.slice(11, 16), at: Date.parse(moment) }; // characters 11 to 16 are the hours and minutes
  });
}

// The city, the five times to draw, today's times and the next prayer.
export async function readPrayers() {
  const { lat, lon, name } = await place(); // where
  const now = Date.now(); // the moment
  const today = await timesOf(new Date(), lat, lon); // today's five
  let shown = today; // the times drawn: today's, or tomorrow's once Isha has passed
  if (!today.some((p) => p.at > now)) shown = await timesOf(new Date(now + 86_400_000), lat, lon);
  const next = shown.find((p) => p.at > now) ?? shown[0]; // the first one still to come
  return { name, today, shown, next };
}
