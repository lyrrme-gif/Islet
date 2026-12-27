// layouts.ts: saved desktop setups (which widgets are on, their looks, places and sizes). The tray menu "Widget layouts" loads and saves them.
import { getSetting, setSetting } from "../settingsStore"; // the switches and looks
import { CATALOG, PLAIN } from "./catalog"; // every widget

type Layout = { on: Record<string, string>; style: Record<string, string>; store: Record<string, string | null> }; // switches, looks, places and sizes
const READY: Record<string, string[]> = { chill: ["deskVisualizer", "deskMusic"], focus: ["deskDay", "deskPrayer"] }; // what Chill and Focus show until you save your own
// The saved places and sizes of every widget.
const KEYS = [...CATALOG.flatMap(([, kind]) => [`islet-desk-${kind}`, `islet-desk-size-${kind}`]), "islet-desk-music-look", "islet-desk-music-tall", "islet-desk-music-wide"];
const where = (slot: string) => `islet-desk-layout-${slot}`; // where one layout is kept
let busy = false; // a layout is being put up

// Remember the desktop as it is now.
function save(slot: string): void {
  const layout: Layout = {
    on: Object.fromEntries(CATALOG.map(([id]) => [id, String(getSetting(id))])),
    style: Object.fromEntries(CATALOG.filter(([, kind]) => !PLAIN.includes(kind)).map(([, kind]) => [kind, String(getSetting(`deskStyle_${kind}`))])),
    store: Object.fromEntries(KEYS.map((key) => [key, localStorage.getItem(key)])),
  };
  localStorage.setItem(where(slot), JSON.stringify(layout));
}

// Put a layout up: close every widget, set places, sizes and looks, then open the ones it has.
async function load(slot: string): Promise<void> {
  let layout: Layout | null = null;
  try { layout = JSON.parse(localStorage.getItem(where(slot)) ?? "null"); } catch { /* broken: treat as never saved */ }
  if (busy || (!layout && !READY[slot])) return; // already at work, or nothing was ever saved here
  busy = true;
  CATALOG.forEach(([id]) => setSetting(id, "off"));
  await new Promise((done) => setTimeout(done, 500)); // let the windows close
  for (const [key, value] of Object.entries(layout?.store ?? {})) { if (value === null) localStorage.removeItem(key); else localStorage.setItem(key, value); }
  for (const [kind, style] of Object.entries(layout?.style ?? {})) setSetting(`deskStyle_${kind}`, style);
  CATALOG.forEach(([id]) => setSetting(id, layout ? layout.on[id] ?? "off" : READY[slot].includes(id) ? "on" : "off"));
  busy = false;
}

// The tray's message: "layout-load-chill" or "layout-save-chill".
export function onLayout(message: string): void {
  const [, action, slot] = message.split("-");
  if (action === "save") save(slot); else void load(slot);
}
