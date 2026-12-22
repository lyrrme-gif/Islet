// topapps.ts (engine tools): TOP APPS. Which apps use the processor and the graphics card most, on one card that refreshes while it is up.

// Call Rust commands.
import { invoke } from "@tauri-apps/api/core";
// Register the tool.
import { registerEngineAction } from "../engineActions";
// The settings.
import { getSetting } from "../settingsStore";
// The view on the island.
import { viewsOn, showTopApps, type TopApps } from "./views";

// Ask Rust for the two lists (this takes about a second).
const read = (): Promise<TopApps> => invoke<TopApps>("top_apps", { count: Number(getSetting("topAppsCount")) });

// One list as words for the model.
const words = (apps: TopApps["cpu"]): string => apps.map((a) => `${a.name} ${Math.round(a.percent)}%`).join(", ") || "nothing noticeable";

registerEngineAction("top_apps", async () => {
  try {
    const apps = await read();
    if (viewsOn()) showTopApps(apps, read);
    return { ok: true, text: `CPU: ${words(apps.cpu)}. GPU: ${words(apps.gpu)}.` };
  } catch (error) {
    return { ok: false, text: `I could not read the apps: ${error instanceof Error ? error.message : String(error)}` };
  }
});
