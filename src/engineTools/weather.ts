// weather.ts (engine tools): WEATHER BY VOICE (task 139, P11). One tool, weather_get: "what is the weather", "will it rain tomorrow in Paris". It asks Open-Meteo (the same free service as the Home weather widget, no key) for the city the user named, or for the city set in Settings > Home, or the place of the internet address. It gives the model a short sentence with now, today or tomorrow, and shows a chip with the temperature. The temperature unit follows Settings > Home (Celsius / Fahrenheit). The row is in enginepage.rs.

// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// The weather words, the unit setting's formatter.
import { CODES, formatTemp, weatherIcon } from "../home/weather";
// The view on the island.
import { viewsOn, showWeather, setLoader, put } from "./views";
// The city set in the settings.
import { getSetting } from "../settingsStore";
// Reading the model's arguments.
import { str } from "./args";

// Ask a web address and give back its answer as an object. Gives up after 7 seconds.
async function getJson<T>(url: string): Promise<T> {
  // A stop switch for a slow answer.
  const stop = new AbortController();
  const timer = window.setTimeout(() => stop.abort(), 7000);
  try {
    // Ask, and read the answer.
    const response = await fetch(url, { signal: stop.signal });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    return (await response.json()) as T;
  } finally {
    // The timer is not needed any more.
    window.clearTimeout(timer);
  }
}

// The picture name of the chip for a weather kind: rain and snow use the info icon, all else too (the chip has no weather pictures); the words carry the news.
const CHIP_ICON = "info";

// weather_get: the weather now, today or tomorrow, for a city.
async function weather(args: Record<string, unknown>, render = showWeather) {
  // The city: said by the user, else the one in the settings, else empty (= found by the internet address).
  const asked = str(args, "city");
  const city = asked || String(getSetting("weatherCity") ?? "").trim();
  // Which day: today (default) or tomorrow.
  const tomorrow = str(args, "day").toLowerCase() === "tomorrow";
  // Where: latitude, longitude and the name to say.
  let lat: number, lon: number, name: string;
  try {
    if (city) {
      // A named city: ask the geocoding service for it.
      const g = await getJson<{ results?: { latitude: number; longitude: number; name: string }[] }>(`https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(city)}&count=1`);
      if (!g.results?.length) return { ok: false, text: `I could not find a city called ${city}.` };
      ({ latitude: lat, longitude: lon, name } = g.results[0]);
    } else {
      // No city anywhere: find the place by the internet address.
      const g = await getJson<{ latitude: number; longitude: number; city?: string }>("https://ipwho.is/");
      lat = g.latitude;
      lon = g.longitude;
      name = g.city || "your area";
    }
    // The forecast: now, and for two days the high, low, weather word and chance of rain.
    const d = await getJson<{
      current: { temperature_2m: number; weather_code: number; is_day: number; time: string };
      hourly: { time: string[]; temperature_2m: number[]; weather_code: number[]; is_day: number[] };
      daily: { temperature_2m_max: number[]; temperature_2m_min: number[]; weather_code: number[]; precipitation_probability_max: number[] };
    }>(`https://api.open-meteo.com/v1/forecast?latitude=${lat}&longitude=${lon}&timezone=auto&forecast_days=2&current=temperature_2m,weather_code,is_day&hourly=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max`);
    // Day 0 = today, day 1 = tomorrow.
    const day = tomorrow ? 1 : 0;
    // The words for the day and for now.
    const word = (CODES[d.daily.weather_code[day]] ?? ["", "cloud"])[0];
    const nowWord = (CODES[d.current.weather_code] ?? ["", "cloud"])[0];
    // The numbers, in the user's unit.
    const hi = formatTemp(d.daily.temperature_2m_max[day]);
    const lo = formatTemp(d.daily.temperature_2m_min[day]);
    const rain = d.daily.precipitation_probability_max?.[day];
    const rainText = typeof rain === "number" ? ` Chance of rain ${Math.round(rain)}%.` : "";
    // The sentence for the model.
    const text = tomorrow
      ? `Tomorrow in ${name}: ${word}, high ${hi}, low ${lo}.${rainText}`
      : `Now in ${name}: ${formatTemp(d.current.temperature_2m)}, ${nowWord}. Today: ${word}, high ${hi}, low ${lo}.${rainText}`;
    // The view: now (or tomorrow), with the next six hours (from noon when it is tomorrow).
    if (viewsOn()) {
      const first = tomorrow ? 36 : d.hourly.time.findIndex((t) => t.slice(0, 13) > d.current.time.slice(0, 13));
      const hours = d.hourly.time.slice(Math.max(0, first), Math.max(0, first) + 6).map((t, i) => {
        const at = Math.max(0, first) + i;
        return { label: t.slice(11, 16), icon: weatherIcon((CODES[d.hourly.weather_code[at]] ?? ["", "cloud"])[1], !d.hourly.is_day[at]), temp: formatTemp(d.hourly.temperature_2m[at]) };
      });
      const code = tomorrow ? d.daily.weather_code[1] : d.current.weather_code;
      render({ city: tomorrow ? `${name}, tomorrow` : name, temp: tomorrow ? hi : formatTemp(d.current.temperature_2m), condition: tomorrow ? word : nowWord, icon: weatherIcon((CODES[code] ?? ["", "cloud"])[1], !tomorrow && !d.current.is_day), range: `H ${hi}  L ${lo}`, hours });
      return { ok: true, text };
    }
    // The chip: the city and the temperature (now, or tomorrow's high).
    const chipText = tomorrow ? `${name} tomorrow ${hi}` : `${name} ${formatTemp(d.current.temperature_2m)}`;
    return { ok: true, text, chip: { text: chipText, icon: CHIP_ICON, tone: "info" as const } };
  } catch (error) {
    // No internet or the service is down.
    return { ok: false, text: `I could not get the weather: ${error instanceof Error ? error.message : String(error)}` };
  }
}
registerEngineAction("weather_get", (args) => weather(args));
// The Today page asks for it without being told to open.
setLoader("weather", () => weather({}, (w) => put("weather", w)));
