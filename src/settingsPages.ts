// settingsPages.ts: the PAGES of the settings window: which pages exist, under which heading, with which icon and words, and which setting goes on which page. It changes no values.
import { SETTINGS, type Setting } from "./settings"; // every setting

export type Page = { id: string; head: string; label: string; about: string; icon: string }; // one sidebar entry (icon = lines on a 24 x 24 grid)

const p = (head: string, id: string, label: string, icon: string, about: string): Page => ({ head, id, label, icon, about }); // short way to write one page

export const PAGES: Page[] = [ // in sidebar order
  p("Island", "island", "Appearance", "M3 5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM8 3v2a2 2 0 0 0 2 2h4a2 2 0 0 0 2-2V3", "Shape, theme and water effects."),
  p("Island", "visibility", "Visibility", "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z", "When the island shows and when it gets out of the way."),
  p("Island", "idle", "Idle pill", "M7 8h10a4 4 0 0 1 0 8H7a4 4 0 0 1 0-8zM7 12h.01M11 12h6", "What the closed island shows."),
  p("Island", "wallpaper", "Wallpaper", "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM10 9a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0zM21 15l-5-5L5 21", "Live video wallpaper behind your icons."),
  p("Island", "desktop", "Desktop widgets", "M3 4h8v8H3zM13 4h8v5h-8zM13 11h8v9h-8zM3 14h8v6H3z", "Music, wave and day widgets on your desktop."),
  p("Island", "shortcuts", "Shortcuts", "M13 2L3 14h9l-1 8 10-12h-9z", "Small buttons beside the closed island."),
  p("Island", "edge", "Edge docks", "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM8 8v8M16 8v8", "Tall pills on the screen edges."),
  p("Windows", "windows", "Customisation", "M3 4h18v16H3zM3 16h18M7 18h.01", "The Islet look on your real taskbar and Start menu."), // taskbar and Start menu
  p("Activities", "popups", "Pop-ups", "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.3 21a2 2 0 0 0 3.4 0", "Volume, alerts, notifications and more."),
  p("Activities", "music", "Music", "M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z", "The music pill, the Music tab and lyrics."),
  p("Activities", "gamemode", "Game mode", "M6 11h4M8 9v4M15 12h.01M18 10h.01M17.3 5H6.7a4 4 0 0 0-4 3.6L2 16a3 3 0 0 0 5.1 2.1L9 16h6l1.9 2.1A3 3 0 0 0 22 16l-.7-7.4a4 4 0 0 0-4-3.6z", "The pill shown while you play."),
  p("Activities", "discord", "Discord", "M3 14v-2a9 9 0 0 1 18 0v2M3 14h3v6H5a2 2 0 0 1-2-2zM21 14h-3v6h1a2 2 0 0 0 2-2z", "Who is talking in your voice channel."),
  p("Activities", "whatsapp", "WhatsApp", "M21 11.5a8.5 8.5 0 0 1-12.4 7.6L3 21l1.9-5.6A8.5 8.5 0 1 1 21 11.5z", "Link your phone and choose how messages show."), // the chat-bubble page
  p("Tabs", "tabs", "Tabs and dock", "M12 3L2 8l10 5 10-5zM2 13l10 5 10-5M2 18l10 5 10-5", "Which tabs the open island has."),
  p("Tabs", "home", "Home", "M3 10l9-7 9 7v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM9 21v-8h6v8", "Home widgets and their settings."),
  p("Tabs", "clipboard", "Clipboard", "M9 2h6v4H9zM16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2M9 12h6M9 16h4", "Copied cards and file drops."),
  p("Tabs", "timer", "Timer", "M10 2h4M12 14l3-3M20 14a8 8 0 1 1-16 0 8 8 0 0 1 16 0z", "Timer and Pomodoro lengths."),
  p("Tabs", "record", "Recording", "M4 6h10a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2zM16 11l6-4v10l-6-4", "Remote control of OBS."),
  p("Assistant", "engine", "Brain", "M9.9 15.5L4 13l5.9-2.5L12 4l2.1 6.5L20 13l-5.9 2.5L12 22zM19 2v4M17 4h4", "AI provider, models, keys and memory."),
  p("Assistant", "voice", "Voice", "M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3zM19 10v2a7 7 0 0 1-14 0v-2M12 19v3", "Push to talk, dictation and subtitles."),
  p("Assistant", "translate", "Translation", "M5 8l6 6M4 14l6-6 2-3M2 5h12M7 2h1M22 22l-5-10-5 10M14 18h6", "Translation card and interpreter."),
  p("Assistant", "cards", "Answer cards", "M3 3v16a2 2 0 0 0 2 2h16M8 17v-4M13 17V7M18 17v-8", "PC stats, network, prayer and other views."),
];

const MOVES: [string, RegExp, string][] = [ // [old section, ids, new page]: everything else stays on its section's page
  ["island", /^(islandVisibility|islandFullscreenHide|islandAppHide|islandHoldSeconds|islandScreen|autoClose)/, "visibility"],
  ["desktop", /^(winBarLook|winBarWater|startLook|startWater)$/, "windows"],
  ["tabs", /^(dropOpen|clipboard)/, "clipboard"],
  ["tabs", /^(timer|pomodoro)/, "timer"],
  ["tabs", /^(obs|record)/, "record"],
  ["engine", /^(voice(?!View)|dictation|subtitles)/, "voice"],
  ["engine", /^(translate|interpreter)/, "translate"],
  ["engine", /^(listen|stats|speedTest|voiceView|netView|topApps|prayer|engineChip|doneSound)/, "cards"],
];

export const pageOf = (s: Setting): string => MOVES.find(([from, ids]) => s.section === from && ids.test(s.id))?.[2] ?? s.section; // the page of one setting
export const settingsOn = (page: string): Setting[] => SETTINGS.filter((s) => pageOf(s) === page); // all settings of one page
export const searchSettings = (words: string): Setting[] => SETTINGS.filter((s) => `${s.label} ${s.help ?? ""}`.toLowerCase().includes(words.toLowerCase())); // the search box
