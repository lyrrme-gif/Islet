// settingsGroups.ts: how the settings window ARRANGES and DRAWS the settings: which card a setting sits in, and which control it gets. It changes no values.

// Bring in the description of one setting.
import type { Setting } from "./settings";

// For each section: the card names, each with a pattern that matches the ids belonging to it. The first match wins.
const GROUPS: Record<string, [string, RegExp][]> = {
  // Task 106: the three "Island visibility" settings get a card of their own under Style.
  island: [["Style", /^(look|theme|blackSwell|dockDrop|dockSlide|autoClose|clickToClose)/], ["Visibility", /./]],
  idle: [["Part styles", /(Style|Format)$/], ["Closed pill", /Place$/], ["When idle", /./]],
  popups: [["System", /^(volume|brightness|bluetooth|power|wifi|lockKeys)/], ["Pill activities", /^(todoReminder|copied|timer|record|shazam)/], ["Alerts", /^alert/], ["Notifications and downloads", /./]],
  gamemode: [["Game mode", /^gameMode(Enabled|Hide|Look)$/], ["What it shows", /./]],
  discord: [["Voice pill", /^discord(Pill|Buttons)$/], ["Discord application", /./]],
  music: [["Music tab", /^tabMusic/], ["Lyrics and text", /^music(Text|Lyric)/], ["Which apps", /^music(Only|Browsers)$/], ["Music pill", /./]],
  tabs: [["Tabs", /^(tabsDock|tabSearch|tabOn_|tabStart)/], ["Clipboard", /^(dropOpen|clipboard)/], ["Recording and OBS", /^(obs|record)/], ["Timer and Pomodoro", /^(timer|pomodoro)/]],
  home: [["Clock", /^clock/], ["Weather", /^weather/], ["Shazam", /^shazam/]],
  wallpaper: [["Folders and start", /(Folder|AutoStart)$/], ["When it pauses", /^wallpaperPause/], ["Music", /Music$/], ["Look and sound", /./]],
  shortcuts: [["Shortcut pills", /./]],
};

// The card name of a setting: its own "group" when it has one, else from the table above.
export function groupOf(setting: Setting): string {
  // Its own name first, then the first matching pattern, then a general name.
  return setting.group ?? GROUPS[setting.section]?.find(([, pattern]) => pattern.test(setting.id))?.[0] ?? "Other";
}

// Which special control a setting gets (undefined = the plain box or drop-down).
export function controlOf(setting: Setting): Setting["control"] {
  // It asked for one itself.
  if (setting.control) return setting.control;
  // A number with both limits and not too many steps: a slider. (A huge range like a port number stays a number box, a slider could never hit the right value.)
  if (setting.kind === "number") return setting.min !== undefined && setting.max !== undefined && (setting.max - setting.min) / (setting.step ?? 1) <= 200 ? "slider" : undefined;
  // Only choices are left to decide.
  if (setting.kind !== "choice") return undefined;
  // The choices.
  const options = setting.options ?? [];
  // Look and theme are picked from pictures, however many there are (settingsWindow.ts draws the tiles).
  if (setting.id === "look" || setting.id === "theme") return "segments";
  // Exactly "on" and "off": a switch.
  if (options.length === 2 && options.every((o) => o.value === "on" || o.value === "off")) return "toggle";
  // A few short choices: a row of buttons. Longer lists stay a drop-down.
  return options.length <= 4 && options.map((o) => o.label).join("").length <= 34 ? "segments" : undefined;
}
