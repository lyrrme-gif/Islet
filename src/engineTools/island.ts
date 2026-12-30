// island.ts (engine tools): THE ISLAND'S OWN TOOLS (task 139, P9): open or close the island, jump to a tab, and flip a few island settings by voice (game mode, the island's look, the idle look). Opening and closing use the island's own functions (notch.ts); a tab is chosen with setTab (tabs/tabs.ts); the settings go through the settings store, so the settings window and everything that listens follow at once. The rows are in enginepage.rs.

// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// Open / close the island (the same moves a click or a shortcut pill makes).
import { openIsland, closeForDrop } from "../notch";
// Choose a tab by its id.
import { setTab } from "../tabs/tabs";
// Read and write settings.
import { getSetting, setSetting } from "../settingsStore";
// Reading the model's arguments.
import { str } from "./args";

// The tabs a voice command may name: the id used in the code and the words people say.
const TABS: Record<string, string> = {
  home: "Home",
  music: "Music",
  timer: "Timer",
  todo: "To-do",
  calendar: "Calendar", // the Calendar tab
  clipboard: "Clipboard",
  record: "Record",
  controls: "Controls",
  wallpaper: "Wallpaper",
};

// island_control: open or close the island, and optionally show a tab.
registerEngineAction("island_control", (args) => {
  // What to do (open when only a tab is named).
  const tab = str(args, "tab").toLowerCase();
  const action = str(args, "action") || (tab ? "open" : "");
  // Close: only an open island closes (the other looks are already small).
  if (action === "close") {
    closeForDrop();
    return { ok: true, text: "The island is closed.", chip: { text: "Island closed", icon: "check", tone: "info" as const } };
  }
  // Anything else than open is not understood.
  if (action !== "open") return { ok: false, text: "I can open or close the island." };
  // A tab was asked for: it must exist and must not be switched off in the settings.
  if (tab) {
    if (!TABS[tab]) return { ok: false, text: `There is no tab called ${tab}.` };
    // Home can never be switched off; the other tabs have a switch "tabOn_<id>".
    if (tab !== "home" && getSetting(`tabOn_${tab}`) === "off") return { ok: false, text: `The ${TABS[tab]} tab is turned off in the settings.` };
    // Show the tab (before opening, so the island opens on it).
    try {
      setTab(tab);
    } catch (error) {
      return { ok: false, text: String(error) };
    }
  }
  // Open the island (an open island stays as it is).
  openIsland();
  return { ok: true, text: tab ? `Opened the ${TABS[tab]} tab.` : "The island is open.", chip: { text: tab ? TABS[tab] : "Island open", icon: "check", tone: "good" as const } };
});

// island_set: game mode, the island's look, the idle look.
registerEngineAction("island_set", (args) => {
  // Which setting and which value.
  const what = str(args, "setting");
  const value = str(args, "value").toLowerCase();
  // Game mode on / off.
  if (what === "game_mode") {
    if (value !== "on" && value !== "off") return { ok: false, text: "Game mode can be on or off." };
    const was = String(getSetting("gameModeEnabled"));
    setSetting("gameModeEnabled", value);
    return { ok: true, text: `Game mode is ${value}.`, chip: { text: `Game mode ${value}`, icon: "check", tone: value === "on" ? ("good" as const) : ("info" as const) }, undo: () => { setSetting("gameModeEnabled", was); return { ok: true, text: `Undone. Game mode is ${was}.`, chip: { text: `Game mode ${was}`, icon: "check", tone: "info" as const } }; } };
  }
  // The look: attached notch or floating pill.
  if (what === "look") {
    if (value !== "attached" && value !== "floating") return { ok: false, text: "The look can be attached or floating." };
    const was = String(getSetting("look"));
    setSetting("look", value);
    return { ok: true, text: `The island is ${value} now.`, chip: { text: value === "attached" ? "Attached" : "Floating", icon: "check", tone: "good" as const }, undo: () => { setSetting("look", was); return { ok: true, text: `Undone. The island is ${was} again.`, chip: { text: was === "attached" ? "Attached" : "Floating", icon: "check", tone: "info" as const } }; } };
  }
  // The idle look: a small pill, or hidden to a thin line.
  if (what === "idle_look") {
    if (value !== "mini" && value !== "hidden") return { ok: false, text: "The idle look can be mini or hidden." };
    const was = String(getSetting("idleLook"));
    setSetting("idleLook", value);
    return { ok: true, text: `The idle island is ${value === "mini" ? "a small pill" : "hidden"} now.`, chip: { text: value === "mini" ? "Small pill" : "Hidden", icon: "check", tone: "good" as const }, undo: () => { setSetting("idleLook", was); return { ok: true, text: `Undone. The idle look is ${was} again.`, chip: { text: was === "mini" ? "Small pill" : "Hidden", icon: "check", tone: "info" as const } }; } };
  }
  return { ok: false, text: "I can change game mode, the look or the idle look." };
});
