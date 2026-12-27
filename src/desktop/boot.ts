// boot.ts: the island window opens and closes the desktop widgets as the switches in Settings > Desktop widgets say.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { listen } from "@tauri-apps/api/event"; // Rust messages
import { CATALOG } from "./catalog"; // every widget
import { onLayout } from "./layouts"; // saved desktop setups
import { audioWatch } from "../audioWatch"; // the sound feed switch
import { getSetting, onSettingChange } from "../settingsStore"; // the settings

// Setting id of each widget's switch.
const SWITCHES: Record<string, string> = Object.fromEntries(CATALOG.map((r) => [r[0], r[1]]));

// Show or remove one widget, as its switch says.
function apply(id: string): void {
  if (id === "deskVisualizer") audioWatch("desk", getSetting(id) === "on"); // Rust reads the sound only while the bars are out
  invoke("desktop_widget", { kind: SWITCHES[id], on: getSetting(id) === "on" }).catch((e) => console.warn("desktop widget", e));
}

// Called once from main.ts after the settings are loaded.
export function initDesktopWidgets(): void {
  localStorage.setItem("islet-desk-edit", "0"); // edit mode is off at every start
  void listen<boolean>("desk-edit", ({ payload }) => { localStorage.setItem("islet-desk-edit", payload ? "1" : "0"); void invoke("desktop_widget", { kind: "done", on: payload }); void invoke("desktop_widget", { kind: "guides", on: payload }); }).catch(() => {}); // the tray tick
  void listen<string>("desk-layout", ({ payload }) => onLayout(payload)).catch(() => {}); // the tray's "Widget layouts"
  const all = () => Object.keys(SWITCHES).forEach(apply); // every widget
  all(); // open them now
  const bar = () => void invoke("taskbar_show", { on: getSetting("taskbarOn") === "on", hide: getSetting("taskbarHideWindows") === "on" }).catch((e) => console.warn("taskbar", e)); // the Islet taskbar
  bar();
  window.setInterval(bar, 3000);
  onSettingChange((id) => { if (id === "taskbarOn" || id === "taskbarHideWindows") bar(); });
  window.setInterval(all, 3000); // bring one back if Explorer restarted and destroyed it
  onSettingChange((id) => { if (id in SWITCHES) apply(id); });
}
