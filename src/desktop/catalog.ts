// catalog.ts: every desktop widget there is: [setting id, kind, name, what it shows, on at first].
export const CATALOG: [string, string, string, string, "on" | "off"][] = [
  ["deskVisualizer", "visualizer", "Visualizer", "A wave that moves with the sound", "off"],
  ["deskDay", "day", "Day", "Huge spaced day name, date and time", "off"],
  ["deskMusic", "music", "Music", "Cover, progress and buttons", "on"],
];
