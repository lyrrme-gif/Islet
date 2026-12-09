// Bring in initNotch (makes the island work) and setSize (gives it a custom size) from notch.ts.
import { initNotch, setSize, setIdleDelay, setLook } from "./notch";
// Bring in the settings store: load the saved values, read one, change one, and hear about changes (also the ones made in the settings window).
import { loadSettings, getSetting, setSetting, onSettingChange } from "./settingsStore";
// Bring in "listen" from Tauri: it lets this page hear the messages (events) that the Rust side sends, for example from the tray menu.
import { listen } from "@tauri-apps/api/event";
// Bring in the type of the island's state, to know which look is on screen now.
import { state } from "./state";
// Bring in initIdle (fills the idle look with the real date, clock hands and battery level) from idle.ts.
import { initIdle } from "./idle";

// Bring in initClickThrough (tells Rust where the island is, so clicks pass through the empty parts of the window) from clickthrough.ts.
import { initClickThrough } from "./clickthrough";

// Find the container box (id "app") that index.html gave us.
const app = document.querySelector<HTMLDivElement>("#app");
// Find the pill box (id "notch") inside it.
const notch = document.querySelector<HTMLDivElement>("#notch");

// If any box is missing, something is wrong with index.html, so stop with a clear message.
if (!app || !notch) throw new Error("Box #app or #notch not found in index.html");

// Read the saved settings first, so everything below starts with the values the user chose last time.
loadSettings();
// Start the island: from now on a click opens and closes it.
initNotch(notch);

// Make the island use the "look" setting (attached or floating). The setting is plain text, so we check it is one of the two allowed words before using it.
function applyLookSetting(): void {
  // Read the current value of the "look" setting.
  const look = getSetting("look");
  // Only a valid look, and only when it differs from what is on screen, is applied (so nothing is redrawn for nothing).
  if ((look === "attached" || look === "floating") && look !== state.look) setLook(look);
}
// Use the saved look right now, at start.
applyLookSetting();
// Whenever the "look" setting changes later (in the settings window, or by the tray below), redraw the island.
onSettingChange((id) => {
  // Other settings are connected in step 5, so only the look matters here.
  if (id === "look") applyLookSetting();
});
// The tray menu (Attached look / Floating look) sends the message "look-changed" with the word attached or floating. Save it as the setting, which also updates the island and the settings window. The ".catch" keeps a plain browser tab (no Tauri) from showing an error: there is simply no tray there.
listen<string>("look-changed", (event) => setSetting("look", event.payload)).catch(() => {});
// Start the idle look: from now on the date, the clock hands and the battery ring show real values.
initIdle();
// Start click-through: from now on Rust knows where the island is, and clicks next to it reach the apps below the window.
initClickThrough(notch);

// TEMPORARY look switch (Phase 6): pressing the L key flips the island between the attached notch and the floating pill. It now goes through the setting (so it is saved and the settings window follows); the real switch is the tray menu and the settings window.
window.addEventListener("keydown", (event) => {
  // Only react to the plain L key (any case), not to L together with Ctrl or Alt (those belong to the browser or Windows).
  if (event.key.toLowerCase() === "l" && !event.ctrlKey && !event.altKey && !event.metaKey) setSetting("look", state.look === "attached" ? "floating" : "attached");
});

// Developer helper: put setSize, setIdleDelay and setLook on the page's "window" under the name "notch", so you can type them in the browser console (press F12). Examples: notch.setSize("open", 600, 240), notch.setIdleDelay(5000) and notch.setLook("floating")
(window as unknown as { notch: { setSize: typeof setSize; setIdleDelay: typeof setIdleDelay; setLook: typeof setLook } }).notch = { setSize, setIdleDelay, setLook };