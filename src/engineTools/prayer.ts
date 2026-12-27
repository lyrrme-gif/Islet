// prayer.ts (engine tools): PRAYER TIMES with a countdown to the next one. Times come from api.aladhan.com (free, no key) for the city in Settings > Home, or the place of the internet address.

// Register the tool.
import { registerEngineAction } from "../engineActions";
// The times themselves (shared with the desktop widget).
import { place, readPrayers } from "../prayerTimes";
// The view on the island.
import { viewsOn, showPrayer } from "./views";

// Other files of the island still take these from here.
export { place, readPrayers };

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
