// catalog.ts: every desktop widget there is: [setting id, kind, name, what it shows, on at first].
export const CATALOG: [string, string, string, string, "on" | "off"][] = [
  ["deskVisualizer", "visualizer", "Visualizer", "A wave that moves with the sound", "off"],
  ["deskDay", "day", "Day", "Huge spaced day name, date and time", "off"],
  ["deskPrayer", "prayer", "Prayer", "Next prayer, countdown and the five times", "off"],
  ["deskMusic", "music", "Music", "Cover, progress and buttons", "on"],
];
// The looks a widget can have: [value, name]. "clear" (no card) is only for the two that started that way.
export const STYLES: [string, string][] = [["black", "Black"], ["glass", "Glass"], ["frost", "Frost"], ["clear", "Clear"]];
export const CLEAR = ["day", "visualizer"]; // the widgets that can go without a card
