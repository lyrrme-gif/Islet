// catalog.ts: every desktop widget there is: [setting id, kind, name, what it shows, on at first].
export const CATALOG: [string, string, string, string, "on" | "off"][] = [
  ["deskVisualizer", "visualizer", "Visualizer", "A wave that moves with the sound", "off"],
  ["deskDay", "day", "Day", "Huge spaced day name, date and time", "off"],
  ["deskPrayer", "prayer", "Prayer", "Next prayer, countdown and the five times", "off"],
  ["deskMusic", "music", "Music", "Cover, progress and buttons", "on"],
];
// The looks of the card widgets: [value, name]. Each is a tab in the widget gallery.
export const STYLES: [string, string][] = [["black", "Black"], ["glass", "Glass"], ["frost", "Frost"]];
export const PLAIN = ["day", "visualizer"]; // these have only their own look: no card, no choice
