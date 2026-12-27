// boot.ts: the island window opens and closes the desktop widgets as the switches in Settings > Desktop widgets say.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { getSetting, onSettingChange } from "../settingsStore"; // the settings

// Setting id of each widget's switch.
const SWITCHES: Record<string, string> = { deskClock: "clock", deskMusic: "music", deskSystem: "system", deskTime: "time", deskStack: "stack", deskCalendar: "calendar", deskDate: "date", deskWeek: "week", deskOrb: "orb" };

// Show or remove one widget, as its switch says.
function apply(id: string): void {
  invoke("desktop_widget", { kind: SWITCHES[id], on: getSetting(id) === "on" }).catch((e) => console.warn("desktop widget", e));
}

// Called once from main.ts after the settings are loaded.
export function initDesktopWidgets(): void {
  const all = () => Object.keys(SWITCHES).forEach(apply); // every widget
  all(); // open them now
  window.setInterval(all, 3000); // bring one back if Explorer restarted and destroyed it
  onSettingChange((id) => { if (id in SWITCHES) apply(id); });
}
