// settingsPages.ts: the PAGES of the settings window: which pages exist, under which heading, with which icon and words, and which setting goes on which page. It changes no values.
import { SETTINGS, type Setting } from "./settings"; // every setting

export type Page = { id: string; head: string; label: string; about: string; icon: string }; // one sidebar entry (icon = lines on a 24 x 24 grid)

const p = (head: string, id: string, label: string, icon: string, about: string): Page => ({ head, id, label, icon, about }); // short way to write one page

export const PAGES: Page[] = [ // in sidebar order
  p("Island", "island", "Appearance", "M4 5h16v4a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4z", "Shape, theme and water effects."),
  p("Island", "visibility", "Visibility", "M2 12s4-6 10-6 10 6 10 6-4 6-10 6S2 12 2 12zM12 10a2 2 0 1 0 .1 0", "When the island shows and when it gets out of the way."),
  p("Island", "idle", "Idle pill", "M6 9h12a3 3 0 0 1 0 6H6a3 3 0 0 1 0-6z", "What the closed island shows."),
  p("Island", "wallpaper", "Wallpaper", "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4", "Live video wallpaper behind your icons."),
  p("Island", "shortcuts", "Shortcuts", "M13 3L5 13h6l-1 8 8-10h-6z", "Small buttons beside the closed island."),
  p("Island", "edge", "Edge docks", "M4 4h16v16H4zM8 8v8M16 8v8", "Tall pills on the screen edges."),
  p("Activities", "popups", "Pop-ups", "M6 16V11a6 6 0 0 1 12 0v5l2 2H4zM10 21h4", "Volume, alerts, notifications and more."),
  p("Activities", "music", "Music", "M9 18V6l10-2v12M7 18a2 2 0 1 0 .1 0M17 16a2 2 0 1 0 .1 0", "The music pill, the Music tab and lyrics."),
  p("Activities", "gamemode", "Game mode", "M7 8h10a4 4 0 0 1 2 8l-3-2H8l-3 2a4 4 0 0 1 2-8zM8 10v3M6.5 11.5h3", "The pill shown while you play."),
  p("Activities", "discord", "Discord", "M5 6h14v10H9l-4 4z", "Who is talking in your voice channel."),
  p("Tabs", "tabs", "Tabs and dock", "M4 6h16M4 12h16M4 18h16", "Which tabs the open island has."),
  p("Tabs", "home", "Home", "M4 11l8-7 8 7v9H4z", "Home widgets and their settings."),
  p("Tabs", "clipboard", "Clipboard", "M7 5h10v16H7zM9 3h6v4H9z", "Copied cards and file drops."),
  p("Tabs", "timer", "Timer", "M12 6a7 7 0 1 0 .1 0M12 9v4l3 2M10 2h4", "Timer and Pomodoro lengths."),
  p("Tabs", "record", "Recording", "M12 5a7 7 0 1 0 .1 0M12 9a3 3 0 1 0 .1 0", "Remote control of OBS."),
  p("Assistant", "engine", "Brain", "M12 3l2 6 6 2-6 2-2 6-2-6-6-2 6-2z", "AI provider, models, keys and memory."),
  p("Assistant", "voice", "Voice", "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM5 11a7 7 0 0 0 14 0M12 18v3", "Push to talk, dictation and subtitles."),
  p("Assistant", "translate", "Translation", "M4 5h9M8 3v2M11 5c-1 5-4 8-7 9M6 9c1 2 3 4 6 5M13 21l4-10 4 10M14.5 18h5", "Translation card and interpreter."),
  p("Assistant", "cards", "Answer cards", "M5 5h14v14H5zM8 15v-3M12 15V8M16 15v-5", "PC stats, network, prayer and other views."),
];

const MOVES: [string, RegExp, string][] = [ // [old section, ids, new page]: everything else stays on its section's page
  ["island", /^(islandVisibility|islandFullscreenHide|islandAppHide|islandHoldSeconds|islandScreen|autoClose)/, "visibility"],
  ["tabs", /^(dropOpen|clipboard)/, "clipboard"],
  ["tabs", /^(timer|pomodoro)/, "timer"],
  ["tabs", /^(obs|record)/, "record"],
  ["engine", /^(voice(?!View)|dictation|subtitles)/, "voice"],
  ["engine", /^(translate|interpreter)/, "translate"],
  ["engine", /^(listen|stats|speedTest|voiceView|netView|topApps|prayer|engineChip)/, "cards"],
];

export const pageOf = (s: Setting): string => MOVES.find(([from, ids]) => s.section === from && ids.test(s.id))?.[2] ?? s.section; // the page of one setting
export const settingsOn = (page: string): Setting[] => SETTINGS.filter((s) => pageOf(s) === page); // all settings of one page
export const searchSettings = (words: string): Setting[] => SETTINGS.filter((s) => `${s.label} ${s.help ?? ""}`.toLowerCase().includes(words.toLowerCase())); // the search box
