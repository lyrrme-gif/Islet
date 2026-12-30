// scenes.ts: Today in the same picture style as the Weather widget: a heavy name top left, the number top right, and a sun over a see-through hill. The sun climbs with the number.
import { el, widget } from "./islandwidgets"; // the shared widget frame

// Make one scene widget. "read" gives the words and how high the sun stands (0 to 1).
type Look = { name: string; value: string; note: string; level: number };
function scene(id: string, label: string, color: string, every: number, read: () => Look | Promise<Look>) {
  let box: HTMLElement;
  const paint = async (): Promise<void> => {
    const look = await read();
    box.querySelector(".sc-name")!.textContent = look.name; // textContent: names can come from outside
    box.querySelector(".sc-value")!.textContent = look.value;
    box.querySelector(".sc-note")!.textContent = look.note;
    box.style.setProperty("--level", String(Math.max(0, Math.min(1, look.level))));
  };
  return widget(id, label, () => {
    box = el("div", "scene", `<i class="sc-sun"></i><i class="sc-hill"></i><b class="sc-name"></b><b class="sc-value"></b><span class="sc-note"></span>`);
    box.style.setProperty("--sun", color);
    return box;
  }, every, () => void paint().catch(() => {})); // no answer: keep what is shown
}

// Today: how far the day and the year are.
export const todayWidget = scene("today", "Today", "#ff9f0a", 30_000, () => {
  const now = new Date();
  const day = (now.getHours() * 60 + now.getMinutes()) / 1440;
  const start = new Date(now.getFullYear(), 0, 1).getTime();
  const year = (now.getTime() - start) / (new Date(now.getFullYear() + 1, 0, 1).getTime() - start);
  return { name: "Today", value: `${Math.floor(day * 100)}%`, note: `Year ${Math.floor(year * 100)}%`, level: day };
});
