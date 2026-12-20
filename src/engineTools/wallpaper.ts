// wallpaper.ts (engine tools): THE WALLPAPER TOOL OF THE VOICE ENGINE (task 139, P8). "Next wallpaper", "go back", "random wallpaper", "stop the live wallpaper". The work is done by wallpaperRemote in the Wallpaper tab (tabs/wallpaper.ts), which does the same as the tab's buttons but also works while the tab is not on screen. The chip shows the name of the wallpaper now shown. The row is in enginepage.rs.

// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// The tab's door for the engine.
import { wallpaperRemote } from "../tabs/wallpaper";
// Reading the model's arguments.
import { str } from "./args";

// wallpaper_control: next, previous, random or stop.
registerEngineAction("wallpaper_control", async (args) => {
  // What to do.
  const action = str(args, "action");
  // Videos or pictures (empty = what was used last).
  const kindText = str(args, "kind");
  const kind = kindText === "video" || kindText === "picture" ? kindText : undefined;
  // Only the four known actions.
  if (action !== "next" && action !== "previous" && action !== "random" && action !== "stop") return { ok: false, text: "I can go to the next, previous or a random wallpaper, or stop the live one." };
  // Do it ("previous" is called "prev" inside).
  const result = await wallpaperRemote(action === "previous" ? "prev" : action, kind);
  // A failure has no chip: the model says why.
  if (!result.ok) return { ok: false, text: result.text };
  // Stopped: a calm info chip.
  if (action === "stop") return { ok: true, text: result.text, chip: { text: "Live wallpaper off", icon: "image", tone: "info" as const } };
  // Otherwise the chip names the new wallpaper (cut short so it fits the island).
  const name = result.name.length > 22 ? `${result.name.slice(0, 21)}…` : result.name;
  return { ok: true, text: result.text, chip: { text: name || "New wallpaper", icon: "image", tone: "good" as const } };
});
