// wallpaperBoot.ts: starts the last live wallpaper again when the app starts (task 101). Only when the setting "Wallpaper: start at launch" is on, the last use was a live video, and that video file still exists (otherwise the screen would turn black).

// invoke = call a Rust command.
import { invoke } from "@tauri-apps/api/core";
// Read the settings.
import { getSetting } from "./settingsStore";
// The remembered last wallpaper, and the place that says which live video plays.
import { getLast, setLive, getPlan } from "./wallpaperState";

// One file of a folder list, as wallpaper.rs sends it (only the path matters here).
type WallFile = { path: string };

// Called once at start (from main.ts, after the settings are loaded).
export async function initWallpaperBoot(): Promise<void> {
  // The setting is off: do nothing.
  if (getSetting("wallpaperAutoStart") !== "on") return;
  // What was used last.
  const last = getLast();
  // Only a live video is started again (a picture wallpaper is kept by Windows itself).
  if (last.kind !== "video" || !last.path) return;
  // What goes where (a save from before the screen choice has no plan: the last video was on every screen).
  const plan = getPlan() ?? { all: last.path, own: {} };
  // Start one choice. Reading the folder and starting the window can fail; a failure just means no live wallpaper there this time.
  const begin = async (path: string, screen: number | null): Promise<void> => {
    // The folder the video lives in (everything before the last slash).
    const folder = path.replace(/[\\/][^\\/]*$/, "");
    const files = await invoke<WallFile[]>("wallpaper_list", { folder, kind: "video" });
    // The video is gone (moved or deleted): leave the normal wallpaper.
    if (!files.some((file) => file.path.toLowerCase() === path.toLowerCase())) return;
    await invoke("wallpaper_start", { path, screen });
    setLive(path);
  };
  try {
    if (plan.all) await begin(plan.all, null);
    for (const [screen, path] of Object.entries(plan.own)) {
      if (path) await begin(path, Number(screen));
      else await invoke("wallpaper_stop", { screen: Number(screen) });
    }
  } catch {
    // Could not start: leave everything as it is.
  }
}
