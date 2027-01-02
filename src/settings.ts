import { CATALOG, PLAIN, STYLES } from "./desktop/catalog"; // every desktop widget
// THE SETTINGS LIST (the "registry"). Every setting of the island is written ONCE here. The settings window will draw its pages from this list, so a new setting later = one new entry here and no new window code.
// This file only DESCRIBES the settings. It does not change the island and it does not save anything yet (saving is step 2).

// The kinds of value a setting can hold: "number" = a number you can type or slide, "choice" = pick one from a short list, "text" = a short piece of text you type or paste (for example a Discord id).
export type SettingKind = "number" | "choice" | "text";

// What a setting's value can be: a number (for "number") or a piece of text (for "choice", for example "attached").
export type SettingValue = number | string;

// One section of the settings window = one entry in the left sidebar. "id" is the short name used in the code, "label" is what the user reads.
export type Section = { id: string; label: string };

// One setting = one row on a page on the right side of the settings window.
export type Setting = {
  // The short unique name used in the code and in the saved file (for example "openWidth"). Never change it later, or saved values get lost.
  id: string;
  // Which section (sidebar entry) this setting belongs to. Must be an id from SECTIONS below.
  section: string;
  // The text the user reads next to the control (for example "Open width").
  label: string;
  // "number", "choice" or "text" (see above).
  kind: SettingKind;
  // The value used when nothing is saved yet, and the value "reset to default" goes back to.
  default: SettingValue;
  // For numbers: the smallest value allowed (optional).
  min?: number;
  // For numbers: the biggest value allowed (optional).
  max?: number;
  // For numbers: how much one click on the arrows changes the value (optional).
  step?: number;
  // For numbers: the unit written after the number, for example "px" (optional).
  unit?: string;
  // For choices: the allowed values with the text to show for each one (optional, only choices have it).
  options?: { value: string; label: string }[];
  // For text settings: true = the box hides what is typed (a password).
  secret?: boolean;
  // A short plain explanation shown under the control (optional).
  help?: string;
  // A small heading shown above this row when it differs from the row before it (optional). Rows of one group should follow each other.
  group?: string;
  // How the settings window draws the control (optional). "segments" = a row of buttons for a choice, "toggle" = an on / off switch for a choice whose values are on and off, "slider" = a slider for a number (see also below). Without it: a drop-down or a number box.
  // "buttons" = a list of buttons chosen from options (shortcut pills), "folder" = a folder chosen in the Windows window.
  control?: "segments" | "toggle" | "slider" | "buttons" | "folder" | "key" | "test" | "dictlog" | "memory" | "whatsapp";
  // "key" = an API key of the engine (task 103): a password box with Save / Remove. The key goes to Rust (enginekeys.rs) and is NEVER kept in these settings, so the saved value of such a setting stays empty.
  // "test" = the Test button of the engine (task 103): asks the chosen provider and model for one tiny answer and shows the result. Not a value either.
  // For text settings: the most characters kept (optional, 200 without it).
  maxLength?: number;
};

// The sidebar entries, in the order they appear from top to bottom. Island comes first, as the user asked.
export const SECTIONS: Section[] = [
  // The size, shape and look of the island.
  { id: "island", label: "Island" },
  // What the island does when you leave it alone.
  { id: "idle", label: "Idle" },
  // The small pop-ups that take the island for a moment (volume first, more later).
  { id: "popups", label: "Pop-ups" },
  // The game pill (FPS, CPU, GPU, RAM) and the list of games it reacts to.
  { id: "gamemode", label: "Game mode" },
  // The Discord voice pill (who is talking in your voice channel).
  { id: "discord", label: "Discord" },
  // The music pill (what is playing: album picture, title, wave; placement and styles come later).
  { id: "music", label: "Music" },
  // The Home tab: its widgets (clock, date, calendar ...) and their settings.
  { id: "home", label: "Home" },
  // The live video wallpaper: folders, look and when it pauses.
  { id: "wallpaper", label: "Wallpaper" },
  // The widgets on the desktop itself.
  { id: "desktop", label: "Desktop widgets" },
  // The tabs of the open island (Home, Timer ...) and the dock under it.
  { id: "tabs", label: "Tabs" },
  // The shortcut pills: small buttons left and right of the closed island (Shazam, tabs, Record, apps).
  { id: "shortcuts", label: "Shortcuts" },
  // The edge docks: tall pills on the left and right edge of the screen (task 92).
  { id: "edge", label: "Edge docks" },
  // The engine (task 103): which AI provider and model answer commands, and the API keys of the providers.
  { id: "engine", label: "Engine" },
  // WhatsApp on the island (task 147): switch it on, link the phone, log out.
  { id: "whatsapp", label: "WhatsApp" },
];

// The size of the open island in pixels (the same numbers as --notch-open-w / -h in style.css). The Home tab uses them to work out its widget grid.
export const OPEN_SIZE = { width: 460, height: 204 };

// Every setting, in the order they appear on their page (top to bottom). The defaults are the same numbers as the start values in style.css.
export const SETTINGS: Setting[] = [
  // ---- Island section ----
  // Which look the island has: stuck to the top edge (notch) or free with a gap (pill). The tray menu will have the same choice.
  { id: "look", section: "island", label: "Look", kind: "choice", default: "attached", options: [{ value: "attached", label: "Attached (notch)" }, { value: "floating", label: "Floating (pill)" }], help: "Attached sticks to the top edge. Floating hangs a little below it." },
  // The theme of the island: plain black (default), see-through glass that bends the desktop behind it, or frosted (only the bottom part bends the desktop). The glass pictures come from Rust (glassdxgi.rs).
  { id: "theme", section: "island", label: "Theme", kind: "choice", default: "default", options: [{ value: "default", label: "Default (black)" }, { value: "glass", label: "Glass" }, { value: "frost", label: "Frost" }, { value: "sunset", label: "Sunset" }, { value: "meadow", label: "Meadow" }, { value: "blossom", label: "Blossom" }, { value: "ocean", label: "Ocean" }, { value: "aurora", label: "Aurora" }, { value: "midnight", label: "Midnight" }, { value: "snow", label: "Snow (white)" }], help: "Sunset to Snow are solid colours that do not depend on your wallpaper. Glass shows the desktop behind the island bent like a lens. Frost is blurred, and only its bottom part bends. While a glass theme is on, screen recorders do not see the island." },
  { id: "paintFall", section: "island", label: "Falling petals and snow", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Only with the Blossom and Snow themes, while the island is open." }, // the falling layer (paint.ts)
  { id: "islandGlassVideo", section: "island", label: "Glass over a live wallpaper", kind: "choice", default: "pictures", options: [{ value: "pictures", label: "Pictures" }, { value: "video", label: "Video (smoother, more GPU)" }], help: "For the Glass and Frost themes. Pictures: the island photographs the screen. Video: while the desktop shows, it plays the wallpaper video behind the glass, which is smoother but uses more of the graphics chip. Over apps it always uses pictures." }, // how the island's glass follows a live wallpaper
  { id: "themeColour", section: "island", label: "Glass: see-through widgets", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Only with the Glass theme: widgets and apps are dark see-through plates." }, // see-through tiles
  { id: "blackSwell", section: "island", label: "Water edge (black and colour themes)", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "The island swells toward the cursor like a drop of water. Glass and Frost always do this by themselves." }, // task 50: kept on the user's request, can be switched off
  { id: "islandScreen", section: "island", label: "Island screen", kind: "choice", default: "main", options: [{ value: "main", label: "Main screen" }, { value: "1", label: "Screen 1" }, { value: "2", label: "Screen 2" }, { value: "3", label: "Screen 3" }, { value: "4", label: "Screen 4" }, { value: "follow", label: "Follow the cursor" }], help: "Which screen the island (and its pills and edge docks) lives on. Follow the cursor: it jumps to the screen you are using." }, // the island can live on any screen (user, 2026-12-20)
  { id: "introAnimation", section: "island", label: "Startup animation", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "When Islet starts, the island grows and writes its name by hand." }, // the handwritten intro
  { id: "islandShadow", section: "island", label: "Island shadow (black theme)", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "A soft dark shadow under the black island and the pill, so they lift off a bright wallpaper. Only in the black theme (Glass and Frost have none). It fades away when the island hides." }, // soft shadow under the island (user, 2026-12-20)
  // Task 127: how the dock comes out under the open island. On = it drops out like a drop of water with a little bounce (and, in the black theme, a thin black neck). Off = it just slides down without a bounce or neck.
  { id: "dockDrop", section: "island", label: "Dock drop", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "The dock under the open island drops out of it like a drop of water, with a little bounce. Off = it only slides down, no bounce. Windows' \"Show animations\" off = it just appears." }, // dock drop look (user, 2026-12-20)
  // Task 133: the dock reacts to the cursor like water (a swell toward it, a bridge to the island, a small lean). Its own switch, in every theme.
  // Task 133: the little slides inside the dock: the lighter pill that glides to the chosen item, and the other tabs sliding out of the grid button.
  { id: "dockSlide", section: "island", label: "Tab slide effects", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "The lighter pill glides (with a little overshoot) to the tab you choose. Off = it jumps straight there." },
  // The island's sizes are NOT settings (user, 2026-12-12): they always stay at the defaults written in style.css.
  // Task 99: optional auto-close of the OPEN island. 0 = off (only a click closes it).
  { id: "autoCloseSeconds", section: "island", label: "Close automatically after", kind: "number", default: 0, min: 0, max: 600, step: 1, unit: "sec", help: "0 = off: only a click closes the open island. Any other number: the open island also closes by itself after that many seconds. The count only runs while the cursor is off the island, and typing in it starts the count again." },
  { id: "clickToClose", section: "island", label: "Click the island to close it", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Only used when Close automatically after is above 0. At 0 a click always closes the island." },
  // Task 106: when is the island on screen at all? Always, or only while the desktop is in front (no app window on top).
  { id: "islandVisibility", section: "island", label: "Island visibility", kind: "choice", default: "always", options: [{ value: "always", label: "Always shown" }, { value: "desktop", label: "Desktop only" }], help: "Always shown: the island is there in every app. Desktop only: inside an app the island hides to a thin line (rest on the top edge to bring it out) and comes back on the desktop." },
  // Task 106: for "Always shown" only: hide the island when the cursor touches it inside an app, so the thing behind it can be clicked.
  // Task 111: in full screen (video, game, F11) the island hides whatever the other settings say.
  { id: "islandFullscreenHide", section: "island", label: "Hide in full screen", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "While a video, game or app fills the whole screen, the island hides to its thin line, whatever the idle look is. Touch the top edge and the line grows; rest there and it comes out." },
  { id: "islandGhost", section: "island", label: "Tap Ctrl to see through", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Put the mouse on the island and tap the left Ctrl key: it turns see-through and your clicks go to what is behind it. It comes back when the mouse leaves, or on a second tap." },

  // ---- Idle section ----
  // How many minutes the closed island waits, untouched, before it shrinks to the mini pill.
  { id: "idleSeconds", section: "idle", label: "Go idle after", kind: "number", default: 180, min: 1, max: 3600, step: 1, unit: "sec", help: "After this time the island shrinks to the mini pill (or hides, see Idle look). The cursor touching the mini pill wakes it up again." },
  // What the island becomes when the idle time is over: the tiny empty pill, or nothing at all (hidden). A hidden island comes back when the cursor rests on the top edge of the screen.
  { id: "idleLook", section: "idle", label: "Idle look", kind: "choice", default: "mini", options: [{ value: "mini", label: "Small pill (mini)" }, { value: "hidden", label: "Hidden" }], help: "Hidden: hold the cursor on the top edge of the screen (middle) to bring the island back." },
  // How long the cursor must rest on the top edge before a hidden island slides out.
  { id: "hiddenWakeSeconds", section: "idle", label: "Hold time to bring it out", kind: "number", default: 0.6, min: 0.1, max: 10, step: 0.1, unit: "sec", help: "Only for the Hidden look: how long the cursor must stay on the top edge before the island comes out." },
  // The four parts of the closed pill (task 60). Each one sits left, in the middle, right, or is off; the pill gets exactly as wide as what is on it.
  { id: "idleClockPlace", section: "idle", label: "Clock", kind: "choice", default: "left", options: [{ value: "left", label: "Left" }, { value: "middle", label: "Middle" }, { value: "right", label: "Right" }, { value: "off", label: "Off" }], help: "Where the clock sits on the closed pill. The pill is as wide as the parts on it." },
  // How the clock looks.
  { id: "idleClockStyle", section: "idle", label: "Clock style", kind: "choice", default: "hands", options: [{ value: "hands", label: "Two hands" }, { value: "face", label: "Hands in a ring" }, { value: "digital", label: "Digital time" }], help: "The digital time follows 24-hour / 12-hour in Settings > Home." },
  // Where the date sits.
  { id: "idleDatePlace", section: "idle", label: "Date", kind: "choice", default: "middle", options: [{ value: "left", label: "Left" }, { value: "middle", label: "Middle" }, { value: "right", label: "Right" }, { value: "off", label: "Off" }] },
  // How the date is written.
  { id: "idleDateFormat", section: "idle", label: "Date format", kind: "choice", default: "wdm", options: [{ value: "wdm", label: "Wed 9 Dec" }, { value: "dm", label: "9 Dec" }, { value: "wd", label: "Wed 9" }, { value: "num", label: "09/12" }] },
  // Where the battery sits.
  { id: "idleBatteryPlace", section: "idle", label: "Battery", kind: "choice", default: "right", options: [{ value: "left", label: "Left" }, { value: "middle", label: "Middle" }, { value: "right", label: "Right" }, { value: "off", label: "Off" }], help: "A PC without a battery shows nothing here, and takes no room." },
  // How the battery looks.
  { id: "idleBatteryStyle", section: "idle", label: "Battery style", kind: "choice", default: "ring", options: [{ value: "ring", label: "Ring" }, { value: "bar", label: "Bar" }, { value: "percent", label: "Number (87%)" }] },
  // Where the weather sits (off by default).
  { id: "idleWeatherPlace", section: "idle", label: "Weather", kind: "choice", default: "off", options: [{ value: "left", label: "Left" }, { value: "middle", label: "Middle" }, { value: "right", label: "Right" }, { value: "off", label: "Off" }], help: "The temperature of the city set in Settings > Home (Weather: city). It takes no room until the weather is known." },
  // How the weather looks.
  { id: "idleWeatherStyle", section: "idle", label: "Weather style", kind: "choice", default: "both", options: [{ value: "both", label: "Picture + temperature" }, { value: "temp", label: "Temperature only" }, { value: "icon", label: "Picture only" }] },

  // ---- Pop-ups section ----
  // Whether changing the speaker volume (or mute) shows a pop-up on the island.
  { id: "volumeEnabled", section: "popups", label: "Volume pop-up", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // How many seconds the volume pop-up stays on the island after the last change.
  { id: "volumeSeconds", section: "popups", label: "Volume pop-up stays for", kind: "number", default: 1.5, min: 0.5, max: 10, step: 0.5, unit: "s" },
  // Whether changing the screen brightness shows a pop-up on the island.
  { id: "brightnessEnabled", section: "popups", label: "Brightness pop-up", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // How many seconds the brightness pop-up stays on the island after the last change.
  { id: "brightnessSeconds", section: "popups", label: "Brightness pop-up stays for", kind: "number", default: 1.5, min: 0.5, max: 10, step: 0.5, unit: "s" },
  // Whether a Bluetooth device connecting or disconnecting shows a pop-up on the island.
  { id: "bluetoothEnabled", section: "popups", label: "Bluetooth pop-up", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // How many seconds the Bluetooth pop-up stays on the island. A little longer than volume, because the person has to read a name.
  { id: "bluetoothSeconds", section: "popups", label: "Bluetooth pop-up stays for", kind: "number", default: 2.5, min: 0.5, max: 10, step: 0.5, unit: "s" },
  // Whether plugging in / pulling out the charger and a low battery show a pop-up on the island.
  { id: "powerPillEnabled", section: "popups", label: "Charger and low battery pop-up", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows Charging / On battery when the charger changes, and Low battery once when the charge falls to the limit below. Only on a PC with a battery." },
  // The charge (percent) at which the Low battery pop-up shows, once, while the PC is not charging.
  { id: "powerLowPercent", section: "popups", label: "Low battery at", kind: "number", default: 20, min: 5, max: 50, step: 5, unit: "%" },
  // How many seconds the power pop-up stays on the island.
  { id: "powerSeconds", section: "popups", label: "Power pop-up stays for", kind: "number", default: 3, min: 1, max: 10, step: 0.5, unit: "s" },
  // Whether connecting to or losing a Wi-Fi network shows a pop-up on the island.
  { id: "wifiPillEnabled", section: "popups", label: "Wi-Fi pop-up", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows the network name with Connected or Disconnected when the PC joins or loses a Wi-Fi network." },
  // How many seconds the Wi-Fi pop-up stays on the island.
  { id: "wifiSeconds", section: "popups", label: "Wi-Fi pop-up stays for", kind: "number", default: 2.5, min: 0.5, max: 10, step: 0.5, unit: "s" },
  // Whether a to-do reaching its due time shows a reminder on the island.
  { id: "todoReminderEnabled", section: "popups", label: "To-do reminder", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows the to-do and Due now when its due time arrives. Set a due time with the clock button next to the typing field on the To-do tab." },
  // How many seconds the to-do reminder stays on the island.
  { id: "todoReminderSeconds", section: "popups", label: "To-do reminder stays for", kind: "number", default: 5, min: 1, max: 20, step: 1, unit: "s" },
  // Whether copying something shows a small "Copied" chip on the island.
  { id: "copiedPillEnabled", section: "popups", label: "Copied pill", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "A small green check and the word Copied (File copied, Picture copied) when you copy something. Passwords copied from a password manager are skipped, like on the Clipboard tab." },
  // How many seconds the Copied chip stays on the island.
  { id: "copiedSeconds", section: "popups", label: "Copied pill stays for", kind: "number", default: 1.5, min: 0.5, max: 5, step: 0.5, unit: "s" },
  // Whether pressing Caps Lock shows a pop-up on the island.
  { id: "lockKeysEnabled", section: "popups", label: "Caps Lock pop-up", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // The small "Unlocked" pop-up on the island when the Windows lock screen is unlocked (task 101, step 5c). It uses the Caps Lock pop-up's time on screen.
  { id: "lockKeysUnlocked", section: "popups", label: "Unlocked pop-up", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // How many seconds the Caps Lock pop-up stays on the island after the last key press.
  { id: "lockKeysSeconds", section: "popups", label: "Caps Lock pop-up stays for", kind: "number", default: 1.5, min: 0.5, max: 10, step: 0.5, unit: "s" },
  // Whether a running timer, pomodoro or stopwatch shows on the closed island (a pill with a small ring and the time; when something else has the main pill it becomes a small side pill).
  { id: "timerPillEnabled", section: "popups", label: "Timer on the pill", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // Whether a chime plays when a timer or a pomodoro part reaches zero.
  { id: "timerSound", section: "popups", label: "Timer: sound at the end", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // How many seconds the "Time's up" message stays on the island after a timer reaches zero.
  { id: "timerAlertSeconds", section: "popups", label: "Timer: \"Time's up\" stays for", kind: "number", default: 6, min: 2, max: 30, step: 1, unit: "s" },
  // Whether a recording shows on the closed island (a red dot, the time and REC; a green "Saved" chip when the file is saved). It needs a link to OBS, so while this is On the app keeps that link open.
  { id: "recordPillEnabled", section: "popups", label: "Recording on the pill", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Needs OBS with its WebSocket server on (OBS > Tools > WebSocket Server Settings). While this is On the app keeps a link to OBS open and tries again every few seconds when OBS is closed. The address and password are in Settings > Tabs." },
  // How many seconds the green "Saved" chip stays on the island after OBS has saved a recording.
  { id: "recordSavedSeconds", section: "popups", label: "Record: \"Saved\" stays for", kind: "number", default: 2.5, min: 1, max: 10, step: 0.5, unit: "s" },
  // Whether a Shazam round shows on the closed island (dancing bars while listening, then a song chip with the cover, title and artist; a click opens the song in Spotify). The round itself is started by the Shazam widget on Home.
  { id: "shazamPillEnabled", section: "popups", label: "Shazam on the pill", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Start a round with the Shazam widget on Home (button or automatic mode). While it listens the pill shows moving bars, then the song." },
  // How many seconds the song chip stays on the island after Shazam found a song.
  { id: "shazamPillSeconds", section: "popups", label: "Shazam: song chip stays for", kind: "number", default: 6, min: 2, max: 20, step: 1, unit: "s" },
  // Whether a notification from any app shows on the island.
  { id: "alertPrayer", section: "popups", label: "Prayer alerts", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Pop-ups around each prayer. Choose the reminders below. City: Settings > Home." }, // alert switch
  { id: "alertPrayerMinutes", section: "popups", label: "Prayer: first reminder before adhan", kind: "number", default: 15, min: 0, max: 60, step: 5, unit: "min", help: "0 = off." }, // alert number
  { id: "alertPrayerSecond", section: "popups", label: "Prayer: second reminder before adhan", kind: "number", default: 5, min: 0, max: 30, step: 1, unit: "min", help: "0 = off." }, // alert number
  { id: "alertPrayerAdhan", section: "popups", label: "Prayer: remind at adhan", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] }, // alert switch
  { id: "alertEvent", section: "popups", label: "Event alerts", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Calendar events: before they start and when they start." }, // alert switch
  { id: "alertEventMinutes", section: "popups", label: "Event: warn this long before", kind: "number", default: 15, min: 0, max: 60, step: 5, unit: "min" }, // alert number
  { id: "alertRain", section: "popups", label: "Rain alert", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Says when rain is likely in the next hours." }, // alert switch
  { id: "alertPc", section: "popups", label: "PC alerts", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Memory or disk C: almost full." }, // alert switch
  { id: "alertBattery", section: "popups", label: "Battery full alert", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Says when the battery is full and still plugged in." }, // alert switch
  { id: "alertSeconds", section: "popups", label: "Alerts stay for", kind: "number", default: 8, min: 3, max: 30, step: 1, unit: "s" }, // alert number
  { id: "notificationsEnabled", section: "popups", label: "Notifications", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Needs the app's notifications to be allowed in Windows (Settings > System > Notifications)." },
  // How many seconds each notification stays on the island. Several waiting ones are shown one after another.
  { id: "notificationsSeconds", section: "popups", label: "Each notification stays for", kind: "number", default: 4, min: 1, max: 20, step: 0.5, unit: "s" },
  // Whether a download shows on the island while a browser saves a file.
  { id: "downloadsEnabled", section: "popups", label: "Downloads", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Watches the Windows Downloads folder. While a download runs the island shows it; the finished (or cancelled) chip stays for the time below." },
  // How many seconds the "finished" or "canceled" chip stays on the island (a running download stays until it is over).
  { id: "downloadsSeconds", section: "popups", label: "Finished download stays for", kind: "number", default: 2.2, min: 0.5, max: 10, step: 0.1, unit: "s" },

  // ---- Game mode section ----
  // Whether game mode works at all: when one of your games is in front the island becomes a slim pill with its numbers. The list of games is under these settings.
  { id: "gameModeEnabled", section: "gamemode", label: "Game mode", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "While a game runs, Caps Lock watching is paused (some anti-cheat programs dislike keyboard hooks). Games are never found by full screen, only from the list below." },
  // Show the frames per second on the pill.
  { id: "gameModeHide", section: "gamemode", label: "Hide in games", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Off: the island never hides while a game is in front, whatever the other hide settings say. On: it tucks away, rest on the top edge to bring it out." }, // the game hide switch
  { id: "gameModeLook", section: "gamemode", label: "Game pill look", kind: "choice", default: "black", options: [{ value: "black", label: "Black" }, { value: "clear", label: "See-through" }], help: "See-through: while a game is in front, the closed island and the pills beside it turn into thin smoked glass, so you see the game behind them. The open island stays solid." },
  { id: "gameModeFps", section: "gamemode", label: "Show FPS", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Counted from the game's DirectX 9 / 10 / 11 / 12 pictures. Games that only use OpenGL or Vulkan show a dash." },
  // Show the processor use on the pill.
  { id: "gameModeCpu", section: "gamemode", label: "Show CPU", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // Show the graphics card use (and its temperature, with an NVIDIA card) on the pill.
  { id: "gameModeGpu", section: "gamemode", label: "Show GPU (with temperature)", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "The temperature needs an NVIDIA card." },
  // Show the memory use on the pill.
  { id: "gameModeRam", section: "gamemode", label: "Show RAM", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // Switch the Discord voice pill on or off.
  { id: "discordPill", section: "discord", label: "Voice pill", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "While you are in a Discord voice channel the island shows who is there (green ring = speaking, dim = muted)." },
  // Show the mute / deafen / leave buttons when the cursor is on the Discord pill.
  { id: "discordButtons", section: "discord", label: "Hover buttons", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "With the cursor on the voice pill, the channel name makes room for mute, deafen and leave buttons." },
  // The Discord application id (the long number of your free developer app at discord.com/developers). Filled in by default (an app ID is not a secret); empty = the Discord pill stays off.
  { id: "discordClientId", section: "discord", label: "Application (client) ID", kind: "text", default: "1577041298769322197", help: "Already filled in with Islet's own Discord app: just click Authorize in Discord. To use your own app, put its ID here, add the redirect http://localhost under OAuth2 and turn on Public Client." },
  // ---- Music section ----
  // Switch the music pill on or off.
  { id: "musicPill", section: "music", label: "Music pill", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "While an app plays something the island shows the album picture, the song and a small wave. Works with every app that shows up in the Windows media controls." },
  // Where the album art sits in the music pill.
  { id: "musicArtPlace", section: "music", label: "Album art", kind: "choice", default: "left", options: [{ value: "left", label: "Left" }, { value: "middle", label: "Middle" }, { value: "right", label: "Right" }, { value: "off", label: "Off" }], help: "Where the album picture sits." },
  // Where the song name sits in the music pill.
  { id: "musicTextPlace", section: "music", label: "Song name", kind: "choice", default: "middle", options: [{ value: "left", label: "Left" }, { value: "middle", label: "Middle" }, { value: "right", label: "Right" }, { value: "off", label: "Off" }], help: "Where the title and artist sit." },
  // What the text part of the music pill shows.
  { id: "musicText", section: "music", label: "Text shows", kind: "choice", default: "lyrics", options: [{ value: "song", label: "Song name" }, { value: "lyrics", label: "Lyrics" }], help: "Lyrics follow the song line by line. Between lines, or when none are found, the song name is shown." },
  // How lyric lines are animated.
  { id: "musicLyricStyle", section: "music", label: "Lyrics style", kind: "choice", default: "dim", options: [{ value: "line", label: "Whole line" }, { value: "words", label: "Word by word" }, { value: "dim", label: "Word by word, rest of the line dim" }, { value: "grow", label: "Word by word, pill grows" }], help: "Used when Text shows is Lyrics. Songs without word timing show the whole line unless guessing is on." },
  // Show every song's lyrics earlier or later.
  { id: "musicLyricOffset", section: "music", label: "Lyrics timing", kind: "number", default: 0, min: -10, max: 10, step: 0.25, unit: "sec", help: "For every song: above 0 = lyrics show earlier, below 0 = later. To fix just one song, use +.25 / −.25 on the Music tab's lyrics; it is remembered for that song." },
  // Keep found lyrics on this PC.
  { id: "musicLyricSave", section: "music", label: "Save lyrics", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Keep found lyrics on this PC, so a song is only searched once. Off = nothing new is saved; lyrics saved before stay and are still used." },
  // The playing app's icon on the Music tab's cover.
  { id: "musicAppIcon", section: "music", label: "Music tab: app icon", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows the icon of the app that is playing on the corner of the cover." },
  // The same icon on the small closed pill.
  { id: "musicPillAppIcon", section: "music", label: "Music pill: app icon", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows the icon of the app or website that is playing on the pill's cover." },
  // Guess word times for lines that have none.
  { id: "musicLyricGuess", section: "music", label: "Guess word timing", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "For songs without word timing, spread the words over the line. It is a guess, so it can be a bit early or late. Off = show those lines whole." },
  // Where the wave sits in the music pill.
  { id: "musicWavePlace", section: "music", label: "Wave", kind: "choice", default: "right", options: [{ value: "left", label: "Left" }, { value: "middle", label: "Middle" }, { value: "right", label: "Right" }, { value: "off", label: "Off" }], help: "Where the moving bars sit." },
  // The look of the album picture in the music pill.
  { id: "musicArtStyle", section: "music", label: "Album art style", kind: "choice", default: "rounded", options: [{ value: "rounded", label: "Plain cover" }, { value: "sleeve", label: "Cover with a record sliding out" }, { value: "label", label: "Record with the cover as its label" }], help: "Sleeve: a square cover with a record behind it, like Lyra's (it turns while the song plays, a needle arm moves along with the song; on the Music tab you can hold the record and turn it to jump forward or back). Label: a round record that turns, with the cover in the middle." },
  // The look of the wave in the music pill.
  { id: "musicWaveStyle", section: "music", label: "Wave style", kind: "choice", default: "bars", options: [{ value: "bars", label: "Bars (from the middle)" }, { value: "equalizer", label: "Equalizer (from the bottom)" }, { value: "sine", label: "Hopping dots" }, { value: "pulse", label: "Dot square" }, { value: "lines", label: "Thin lines" }], help: "How the moving part looks. Where it sits is set by dragging it on the pill in the preview." },
  { id: "musicPillGlow", section: "music", label: "Music pill: colour glow", kind: "choice", default: "off", options: [{ value: "off", label: "Off" }, { value: "aura", label: "Soft blobs" }, { value: "glow", label: "Glow" }], help: "A colour glow in the cover colours behind the closed music pill, cut to the island shape. Off = plain black. Soft blobs = three light blobs that drift. Glow = big soft glows in the cover colours. It swells with the sound and at a beat." }, // the pill glow is a choice, plain by default (user, 2026-12-20)
  // Equalizer bars along the bottom edge of the music pill (the same effect as the Music tab's Bars, small).
  // Hide sessions that Windows calls a video.
  { id: "musicOnly", section: "music", label: "Music only", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Hides anything the app reports as a video. Some browsers report videos as music: switch browsers off below if that happens." },
  // Allow or ignore all web browsers at once.
  { id: "musicBrowsers", section: "music", label: "Show browsers", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Off = nothing playing in a web browser reaches the music pill." },
  // Music tab: button style.
  { id: "tabMusicButtons", section: "music", label: "Music tab: buttons", kind: "choice", default: "solid", options: [{ value: "plain", label: "Plain" }, { value: "circle", label: "Circles" }, { value: "solid", label: "White play button" }] },
  // Music tab: time line style.
  { id: "musicMovingCover", section: "music", label: "Music widget: moving cover", kind: "choice", control: "toggle", default: "on", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "Plays the song's short looping video on the Home music card, when Apple Music has one. Otherwise the still cover shows." },
  { id: "tabMusicLine", section: "music", label: "Music tab: time line", kind: "choice", default: "wavy", options: [{ value: "bar", label: "Bar" }, { value: "dot", label: "Bar with knob" }, { value: "wavy", label: "Flowing wave" }, { value: "pixels", label: "Pixels" }, { value: "song", label: "Song shape" }, { value: "dots", label: "Dots" }, { value: "ticks", label: "Ticks" }, { value: "pulse", label: "Pulse" }] },
  { id: "tabMusicBackdrop", section: "music", label: "Music tab: colour background", kind: "choice", default: "off", options: [{ value: "aura", label: "Soft blobs" }, { value: "glow", label: "Glow" }, { value: "off", label: "None" }], help: "The colour behind the player and the lyrics. Soft blobs = three light blobs that drift. Glow = a black card with big soft glows in the cover colours. None = plain black. Uses the colours of the album cover." }, // the old Lyra look is a choice next to the current one (user, 2026-12-20)
  { id: "tabMusicWave", section: "music", label: "Music tab: bottom edge effect", kind: "choice", default: "off", options: [{ value: "on", label: "Wave" }, { value: "off", label: "Off" }] }, // a soft white mountain wave at the bottom of the island (user, 2026-12-11)
  { id: "tabMusicWaveColour", section: "music", label: "Music tab: bottom wave colour", kind: "choice", default: "white", options: [{ value: "white", label: "White" }, { value: "cover", label: "Colour of the cover" }], help: "The wave along the bottom edge, shaped by the sound (bass left, treble right). Cover = two strong colours from the album cover, with a glow and a beat flash (the cover and play button flash too)." }, // the wave follows the music's colour (user, 2026-12-16)
  { id: "tabMusicLineColour", section: "music", label: "Music tab: time line colour", kind: "choice", default: "white", options: [{ value: "white", label: "White" }, { value: "cover", label: "Colour of the cover" }], help: "The time line and the glow of the sung lyrics." }, // its own switch, apart from the wave (user, 2026-12-29)
  { id: "tabMusicTilt", section: "music", label: "Music tab: cover leans toward the mouse", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] }, // the cover looks at the mouse (like Lyra)
  // Task 133: the faint coloured glow under the dock on the Music tab, apart from the colour wash.
  // ---- Tabs section ----
  // Show the dock (the bar of icons under the open island that switches tabs) or hide it. It also hides by itself when fewer than two tabs are on, because one tab needs no bar to choose from.
  { id: "tabName", section: "tabs", label: "Name of the open tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows the tab's name beside its icon in the top bar." }, // tabs.ts
  { id: "tabsDock", section: "tabs", label: "Tab icons", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "The tab icons at the top left of the open island. They hide by themselves when only one tab is on." },
  // Whether the Home tab exists in the open island. (The id is "tabOn_" + the tab's id: main.ts finds the switch of every tab by that name, so a new tab = one new entry like this one.)
  { id: "tabOn_home", section: "tabs", label: "Home tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "At least one tab always stays on." },
  // Whether the Music tab exists.
  { id: "tabOn_music", section: "tabs", label: "Music tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // Whether the Timer tab exists in the open island.
  { id: "tabOn_timer", section: "tabs", label: "Timer tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // Whether the To-do tab exists in the open island.
  { id: "tabOn_todo", section: "tabs", label: "To-do tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // Whether the Calendar tab exists in the open island.
  { id: "tabOn_calendar", section: "tabs", label: "Calendar tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // Whether the Clipboard tab exists in the open island (cards of the files you dropped on it).
  { id: "tabOn_clipboard", section: "tabs", label: "Clipboard tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // Keep the copied things after the app is closed. Off (the default) = the list starts empty every time and the saved copies of files and pictures are deleted at the start.
  // Whether dragging a file over the pill opens the island on the Clipboard tab so the file can be dropped there.
  { id: "dropOpenEnabled", section: "tabs", label: "Drag a file onto the pill", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On: dragging a file over the pill opens the island on the Clipboard tab; drop it there to keep it. If you drag away without dropping, the island closes again. Needs the Clipboard tab to be on." },
  { id: "clipboardKeep", section: "tabs", label: "Clipboard: keep after restart", kind: "choice", default: "off", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "Off: the Clipboard tab starts empty every time. On: the files you dropped are kept on this PC until you remove them." },
  // Whether the Record tab exists in the open island (remote control of OBS Studio).
  { id: "tabOn_record", section: "tabs", label: "Record tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Needs OBS Studio 28 or newer with its WebSocket server switched on (OBS: Tools > WebSocket Server Settings > Enable)." },
  // The Controls tab (brightness and volume sliders, Wi-Fi, Bluetooth, night light, focus, mute, power mode).
  { id: "tabOn_controls", section: "tabs", label: "Controls tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Brightness and volume sliders, Wi-Fi, Bluetooth, night light, focus, mute and the power mode. A control this PC does not have is greyed out." },
  // The Wallpaper tab (live video wallpaper behind the desktop icons, task 101).
  { id: "tabOn_wallpaper", section: "tabs", label: "Wallpaper tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Plays a video as your desktop wallpaper, behind the icons. Pick a folder of videos (mp4, webm, mov)." },
  { id: "tabOn_chat", section: "tabs", label: "Chat tab", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Type a request to the AI and see what each tool did." },
  { id: "deskGlassLive", section: "desktop", label: "Live glass", kind: "choice", control: "toggle", default: "on", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "On: the glass widgets keep taking pictures of a live wallpaper, so they move with it. Off: one picture only, which is lighter on the PC." }, // also a switch in the widget menu
  { id: "waveVisibility", section: "desktop", label: "Wave visibility", kind: "choice", default: "desktop", options: [{ value: "always", label: "Always shown" }, { value: "desktop", label: "Desktop only" }], help: "Desktop only: the wave widget is shown while the desktop is in front and hidden inside an app. Always shown: it stays in every app." }, // like the island's visibility setting
  { id: "deskGlassVideo", section: "desktop", label: "Smooth live glass (video)", kind: "choice", control: "toggle", default: "on", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "On: the music widget plays the live wallpaper's video behind its glass, smoother but uses more of the graphics chip. Off: it takes pictures of the desktop." }, // also a switch in the widget menu
  { id: "deskPrayerGlow", section: "desktop", label: "Prayer reminder glow", kind: "choice", control: "toggle", default: "on", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "In the last 10 minutes before a prayer, its box on the Prayer widget glows softly." },
  { id: "deskSnap", section: "desktop", label: "Snap widgets into line", kind: "choice", control: "toggle", default: "on", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "While you drag a widget in edit mode, it jumps into line with the other widgets and the middle of the screen, and a guide line shows it." },
  { id: "winBarLook", section: "desktop", group: "Taskbar", label: "Windows taskbar look", kind: "choice", default: "off", options: [{ value: "off", label: "Off" }, { value: "glass", label: "Glass" }, { value: "frost", label: "Frost" }], help: "Paints your real Windows taskbar. Turn off Windhawk's Taskbar Styler while using it. It goes back to normal when Islet quits." }, // src-tauri/src/winbar.rs
  { id: "startLook", section: "desktop", group: "Start menu", label: "Windows Start menu and search look", kind: "choice", default: "off", options: [{ value: "off", label: "Off" }, { value: "glass", label: "Glass" }, { value: "frost", label: "Frost" }, { value: "clear", label: "Clear (no blur)" }], help: "Gives your real Windows Start menu the Islet look with bigger icons. It goes back to normal when Islet closes." }, // src-tauri/src/winstart.rs
  { id: "startWater", section: "desktop", group: "Start menu", label: "Start menu and search water edge", kind: "choice", control: "toggle", default: "off", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "With Glass or Frost: the edge swells toward the cursor like water." }, // native/starttap/tap.cpp
  { id: "winBarWater", section: "desktop", group: "Taskbar", label: "Windows taskbar water edge", kind: "choice", control: "toggle", default: "on", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "With Glass or Frost: the top of each piece swells toward the cursor like water." }, // native/taskbartap/swell.h
  { id: "deskGlassWater", section: "desktop", label: "Water edge on glass", kind: "choice", control: "toggle", default: "off", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "The edge of the glass widgets swells toward the cursor like water, as the island does." }, // also a switch in the widget menu
  ...CATALOG.filter(([, kind]) => !PLAIN.includes(kind)).map(([, kind, label]): Setting => ({ id: `deskStyle_${kind}`, section: "desktop", label: `${label}: look`, help: "Black: a solid black card. Glass: bends the desktop behind it. Frost: black on top, glass at the bottom.", kind: "choice", default: "glass", options: STYLES.map(([value, name]) => ({ value, label: name })) })), // one look per card widget
  ...CATALOG.map(([id, , label, help, on]): Setting => ({ id, section: "desktop", label, help, kind: "choice", default: on, options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] })), // one switch per widget
  // The folder the Wallpaper tab lists its videos from.
  { id: "wallpaperFolder", section: "wallpaper", label: "Videos folder", kind: "text", default: "", control: "folder", maxLength: 1000, help: "The Wallpaper tab shows the videos inside this folder." },
  // The folder the Wallpaper tab lists its pictures from (they become the normal Windows wallpaper). Empty = your Pictures\Wallpapers folder, or Pictures.
  { id: "wallpaperPicFolder", section: "wallpaper", label: "Pictures folder", kind: "text", default: "", control: "folder", maxLength: 1000, help: "The Wallpaper tab shows the pictures (jpg, png, bmp) inside this folder. Empty = Pictures\\Wallpapers." },
  // Start the last live wallpaper again when the app starts (only if its file still exists).
  { id: "wallpaperAutoStart", section: "wallpaper", label: "Start at launch", kind: "choice", default: "on", control: "toggle", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On: the live video you used last plays again when the app starts." },
  // How the live video fills the screen: "fill" crops the edges, "fit" shows the whole video with black bars.
  { id: "wallpaperDefaultFit", section: "wallpaper", label: "Video fit", kind: "choice", default: "fit", control: "segments", options: [{ value: "fit", label: "Original" }, { value: "fill", label: "Fill" }, { value: "stretch", label: "Stretch" }], help: "For videos you have not set yourself in the Wallpaper tab. Original shows the whole video, Fill crops the edges, Stretch bends it to the screen." },
  // How blurred the live video is (0 = sharp).
  { id: "wallpaperBlur", section: "wallpaper", label: "Blur", kind: "number", default: 0, min: 0, max: 40, step: 1, unit: "px", control: "slider", help: "Softens the live video, so icons are easier to read." },
  // How much the live video is darkened (0 = not at all).
  { id: "wallpaperDim", section: "wallpaper", label: "Dim", kind: "number", default: 0, min: 0, max: 90, step: 5, unit: "%", control: "slider", help: "Darkens the live video." },
  // How fast the live video plays (1 = normal).
  { id: "wallpaperSpeed", section: "wallpaper", label: "Speed", kind: "number", default: 1, min: 0.25, max: 2, step: 0.25, unit: "x", control: "slider", help: "1 = normal speed. Lower is slow motion." },
  // Sound of the live video (a wallpaper is silent by default).
  { id: "wallpaperMute", section: "wallpaper", label: "Mute", kind: "choice", default: "on", control: "toggle", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On: the live video is silent. Off: it plays its sound (Windows may block sound until you click once)." },
  // Whether the live video stops while the laptop runs on battery (saves power; it plays again when plugged in).
  { id: "wallpaperPauseBattery", section: "wallpaper", label: "Pause on battery", kind: "choice", default: "off", control: "toggle", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "On: the live video pauses while the charger is unplugged, and plays again when you plug it in. Saves battery." },
  // The most pictures per second the live video is drawn with (Auto = as the video itself is made).
  { id: "wallpaperFps", section: "wallpaper", label: "Frame-rate cap", kind: "choice", default: "auto", control: "segments", options: [{ value: "auto", label: "Auto" }, { value: "30", label: "30" }, { value: "15", label: "15" }], help: "Limits how often the live video is redrawn. 30 or 15 is lighter on the PC (the video looks a little less smooth). Auto = no limit." },
  // Whether the live video stops while one of your games runs (the games of Settings > Game mode).
  { id: "wallpaperPauseGame", section: "wallpaper", label: "Pause while gaming", kind: "choice", default: "on", control: "toggle", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On: the live video pauses while a game from the Game mode list runs, so the game gets all the power. Full screen apps have their own switch." },
  // Whether the live video stops while an app fills the whole screen (you cannot see it then).
  { id: "wallpaperPauseFullscreen", section: "wallpaper", label: "Pause in full screen", default: "on", kind: "choice", control: "toggle", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "On: the live video pauses while an app fills the whole screen. Off: it keeps playing." },
  // Whether the live video stops while any app window is focused.
  { id: "wallpaperPauseApp", section: "wallpaper", label: "Pause while an app is focused", default: "off", kind: "choice", control: "toggle", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "On: the live video plays only while the desktop is in front. Off: it keeps playing behind your apps." },
  // Whether the live video stops while the screen is locked (nobody sees it).
  { id: "wallpaperPauseLock", section: "wallpaper", label: "Pause when locked", kind: "choice", default: "on", control: "toggle", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On: the live video pauses while the screen is locked (Win + L)." },
  // Music mode of the live wallpaper (task 101, step 4): while a song plays, the wallpaper shows the cover, the title and the synced lyrics.
  { id: "wallpaperMusic", section: "wallpaper", label: "Music mode", kind: "choice", default: "off", control: "toggle", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "On: while a song plays, the wallpaper shows its cover, title and synced lyrics instead of the video. When the music stops, the video comes back. Needs a live video wallpaper." },
  { id: "wallpaperLockMusic", section: "wallpaper", label: "Lock screen: album art", kind: "choice", default: "off", control: "toggle", options: [{ value: "off", label: "Off" }, { value: "on", label: "On" }], help: "On: the Windows lock screen shows the cover of the song that plays (a still picture with the title and artist). It changes when the song changes. Use Restore lock in the Wallpaper tab to get your old lock screen back." },
  // Where OBS is. Almost always this PC.
  { id: "obsHost", section: "tabs", label: "OBS address", kind: "text", default: "127.0.0.1", help: "127.0.0.1 = OBS on this PC." },
  // The port of OBS' WebSocket server (OBS shows it in its settings).
  { id: "obsPort", section: "tabs", label: "OBS port", kind: "number", default: 4455, min: 1, max: 65535, step: 1 },
  // The password of OBS' WebSocket server, if it has one. Saved on this PC only.
  { id: "obsPassword", section: "tabs", label: "OBS password", kind: "text", secret: true, default: "", help: "Only needed if OBS asks for one. Kept on this PC." },
  // The folder the recordings are listed from. Empty = the folder OBS itself records into.
  { id: "recordFolder", section: "tabs", label: "Recordings folder", kind: "text", default: "", control: "folder", maxLength: 1000, help: "OBS records into this folder. Reset gives OBS its old folder back." },
  // Which tab is shown when the app starts.
  { id: "tabStart", section: "tabs", label: "Start tab", kind: "choice", default: "home", options: [{ value: "home", label: "Home" }, { value: "music", label: "Music" }, { value: "timer", label: "Timer" }, { value: "todo", label: "To-do" }, { value: "calendar", label: "Calendar" }, { value: "clipboard", label: "Clipboard" }, { value: "record", label: "Record" }, { value: "controls", label: "Controls" }, { value: "wallpaper", label: "Wallpaper" }], help: "The tab shown when the app starts. If that tab is switched off, the first tab that is on is shown." },
  // Does the island open on the Home tab every time (yes), or on the tab you used last (no)?
  { id: "tabSearch", section: "tabs", label: "Tab search", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "The search pill at the top of the open island. Pin a tab there to keep its icon at the top left." }, // the search pill
  { id: "tabStartHome", section: "tabs", label: "Open on Home every time", kind: "choice", default: "on", options: [{ value: "on", label: "Yes" }, { value: "off", label: "No, open on the last tab" }] },
  { id: "homeApps", section: "home", label: "Pinned apps", kind: "choice", default: "on", options: [{ value: "on", label: "Show" }, { value: "off", label: "Hide" }], help: "The apps you pinned from the top search, under the Home widgets." }, // the apps row
  // Clock widgets (on the Home tab): 24-hour or 12-hour (with AM / PM).
  { id: "clockFormat", section: "home", label: "Clock: time format", kind: "choice", default: "24", options: [{ value: "24", label: "24-hour" }, { value: "12", label: "12-hour (AM / PM)" }] },
  // Clock widget: show the seconds (the digits and the second hand) or not.
  { id: "clockSeconds", section: "home", label: "Clock: seconds", kind: "choice", default: "on", options: [{ value: "on", label: "Show" }, { value: "off", label: "Hide" }] },
  // Clock widget: the face of the medium and big sizes.
  // Clock widget: the second city shown under the time on the Big time face.
  // Weather widget (on the Home tab): the city (empty = found by the internet address, like Lyra) and the unit.
  { id: "weatherCity", section: "home", label: "Weather: city", kind: "text", default: "", help: "The city the Weather widget shows, for example Casablanca. Leave it empty to find the place automatically." },
  { id: "weatherUnit", section: "home", label: "Weather: unit", kind: "choice", default: "C", options: [{ value: "C", label: "Celsius (°C)" }, { value: "F", label: "Fahrenheit (°F)" }] },
  // Shazam widget (on the Home tab): manual = only the button; automatic = it finds each NEW song by itself (only while a song plays, at least 90 seconds apart).
  { id: "shazamAuto", section: "home", label: "Shazam: find songs", kind: "choice", default: "manual", options: [{ value: "manual", label: "Manual (button only)" }, { value: "automatic", label: "Automatic (each new song)" }], help: "Automatic only works while a music player reports the song, and never more than once every 90 seconds." },
  // Shazam widget: how long the PC listens when the player does not report the song (Shazam needs about 10 seconds to be sure).
  { id: "shazamSeconds", section: "home", label: "Shazam: listening time", kind: "number", default: 10, min: 5, max: 12, step: 1, unit: "sec" },
  // Timer tab: the length the timer starts with, and the length its round button goes back to. A timer you pick by hand (quick minutes or scroll) is not changed by this.
  { id: "timerMinutes", section: "tabs", label: "Timer: default length", kind: "number", default: 25, min: 1, max: 180, step: 1, unit: "min", help: "The length the Timer starts with, and the length its round button goes back to." },
  // Pomodoro mode of the Timer tab: the lengths of the three parts and how many focus rounds come before the long break.
  { id: "pomodoroFocus", section: "tabs", label: "Pomodoro: focus length", kind: "number", default: 25, min: 1, max: 180, step: 1, unit: "min" },
  { id: "pomodoroShort", section: "tabs", label: "Pomodoro: short break", kind: "number", default: 5, min: 1, max: 180, step: 1, unit: "min" },
  { id: "pomodoroLong", section: "tabs", label: "Pomodoro: long break", kind: "number", default: 15, min: 1, max: 180, step: 1, unit: "min" },
  { id: "pomodoroRounds", section: "tabs", label: "Pomodoro: rounds before the long break", kind: "number", default: 4, min: 1, max: 12, step: 1, help: "After this many focus rounds the break is the long one." },
  // ---- Shortcuts section (task 91) ----
  // When the shortcut pills show: only while the cursor touches the closed island (default), always while it is closed, or never.
  { id: "shortcutsMode", section: "shortcuts", label: "Show shortcut pills", kind: "choice", default: "touch", options: [{ value: "touch", label: "When the cursor touches the island" }, { value: "always", label: "Always (while closed)" }, { value: "off", label: "Never" }], help: "Small round buttons on the left and right of the closed island. They are never shown while the island is open, mini or hidden." },
  // The buttons on the right side, in order. Saved as words separated by | (chosen from a list in the settings window).
  { id: "shortcutsRight", section: "shortcuts", label: "Right side", kind: "text", default: "clipboard|record", control: "buttons", maxLength: 3000, help: "The buttons on the right of the island, from the inside out. Up to 8." },
  // The buttons on the left side.
  { id: "shortcutsLeft", section: "shortcuts", label: "Left side", kind: "text", default: "shazam", control: "buttons", maxLength: 3000, help: "The buttons on the left of the island. Up to 8." },
  // ---- Edge docks section (tasks 92 / 94) ----
  // The two docks: each one can be switched off.
  { id: "edgeLeft", section: "edge", group: "Docks", control: "toggle", label: "Left dock: Windows apps", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Your programs, folders and links. Choose them in Left dock buttons below. With none, this dock does not show." },
  { id: "edgeRight", section: "edge", group: "Docks", control: "toggle", label: "Right dock: island functions", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Clipboard, Shazam and Record, chosen in Right dock buttons below. Drop files on it to keep them in the Clipboard." },
  // How the docks look.
  { id: "edgeSize", section: "edge", group: "Look", control: "segments", label: "Button size", kind: "choice", default: "medium", options: [{ value: "small", label: "Small" }, { value: "medium", label: "Medium" }, { value: "large", label: "Large" }] },
  { id: "edgeRound", section: "edge", group: "Look", control: "segments", label: "Corners", kind: "choice", default: "soft", options: [{ value: "sharp", label: "Sharp" }, { value: "soft", label: "Soft" }, { value: "pill", label: "Pill" }] },
  { id: "edgeNames", section: "edge", group: "Look", control: "segments", label: "Show names", kind: "choice", default: "edit", options: [{ value: "edit", label: "Hidden" }, { value: "always", label: "Always" }], help: "Always = every button has its name next to it, so the dock is wider." },
  { id: "edgeOpacity", section: "edge", group: "Look", control: "slider", label: "Opacity", kind: "number", default: 100, min: 30, max: 100, step: 5, unit: "%" },
  // Where the docks sit on the screen edge.
  { id: "edgeLeftPos", section: "edge", group: "Position", control: "slider", label: "Left dock height", kind: "number", default: 50, min: 0, max: 100, step: 1, unit: "%", help: "0 = top of the screen, 50 = middle, 100 = bottom. You can also drag the docks in the preview." },
  { id: "edgeRightPos", section: "edge", group: "Position", control: "slider", label: "Right dock height", kind: "number", default: 50, min: 0, max: 100, step: 1, unit: "%" },
  // When and how the docks come out and go away.
  { id: "edgeDwell", section: "edge", group: "Behaviour", control: "slider", label: "Wait before it comes out", kind: "number", default: 250, min: 0, max: 1500, step: 50, unit: "ms", help: "How long the cursor must rest on the screen edge. 0 = at once." },
  { id: "edgeHide", section: "edge", group: "Behaviour", control: "slider", label: "Stay after the cursor leaves", kind: "number", default: 500, min: 100, max: 3000, step: 100, unit: "ms" },
  { id: "edgeZone", section: "edge", group: "Behaviour", control: "segments", label: "Edge touch zone", kind: "choice", default: "thin", options: [{ value: "thin", label: "Thin (2 px)" }, { value: "normal", label: "Normal (6 px)" }, { value: "wide", label: "Wide (12 px)" }], help: "How close to the very edge the cursor must be. Wide is easier to hit." },
  { id: "edgeBand", section: "edge", group: "Behaviour", control: "segments", label: "Where on the edge", kind: "choice", default: "dock", options: [{ value: "dock", label: "At the dock's height" }, { value: "edge", label: "Anywhere on the edge" }] },
  { id: "edgeSpeed", section: "edge", group: "Behaviour", control: "segments", label: "Slide speed", kind: "choice", default: "normal", options: [{ value: "fast", label: "Fast" }, { value: "normal", label: "Normal" }, { value: "slow", label: "Slow" }] },
  { id: "edgeDragShow", section: "edge", group: "Behaviour", control: "toggle", label: "Come out when dragging a file", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Drag a file toward the edge and the dock slides out to catch it." },
  { id: "edgeCloseAfter", section: "edge", group: "Behaviour", control: "toggle", label: "Close after using a button", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }] },
  // ---- Engine section (task 103) ----
  // Which provider answers when you give the island a command. Every provider needs its own key (below).
  { id: "engineProvider", section: "engine", group: "Brain", label: "Provider", kind: "choice", default: "openrouter", options: [{ value: "openrouter", label: "OpenRouter" }, { value: "groq", label: "Groq" }, { value: "gemini", label: "Gemini" }, { value: "openai", label: "OpenAI" }, { value: "claude", label: "Claude" }], help: "The AI service that answers. It runs in the cloud with your own key: nothing runs on this PC. Switch any time." },
  // Spare provider: when the one above is busy, another one with a saved key answers.
  { id: "engineSpare", section: "engine", group: "Brain", label: "Spare provider when busy", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = if the provider above is out of tokens or cannot be reached, another provider you saved a key for answers instead. Your question is then sent to that one." },
  // The Test button: asks the provider above (with its model and key) for one tiny answer, so you know the key and the model name work.
  { id: "engineTest", section: "engine", group: "Brain", label: "Test connection", kind: "text", default: "", control: "test", help: "Sends one tiny question to the chosen provider and shows the answer or the error." },
  // The model of each provider. Names change over time: if a model stops working, type another name from that provider's own model list.
  { id: "engineModel_openrouter", section: "engine", group: "Models", label: "OpenRouter model", kind: "text", default: "google/gemini-3.8-flash", maxLength: 120, help: "A model name from openrouter.ai/models (the same default as Lyra)." },
  { id: "engineModel_groq", section: "engine", group: "Models", label: "Groq model", kind: "text", default: "openai/gpt-oss-120b", maxLength: 120, help: "A model name from console.groq.com (the same default as Lyra). If the test says the model does not exist, pick one your key can use." },
  { id: "engineModel_gemini", section: "engine", group: "Models", label: "Gemini model", kind: "text", default: "gemini-3.5-flash-lite", maxLength: 120, help: "A model name from ai.google.dev (Google itself suggested this one when the old default was refused)." },
  { id: "engineModel_openai", section: "engine", group: "Models", label: "OpenAI model", kind: "text", default: "gpt-4o-mini", maxLength: 120, help: "A model name from platform.openai.com." },
  { id: "engineModel_claude", section: "engine", group: "Models", label: "Claude model", kind: "text", default: "claude-haiku-5-5", maxLength: 120, help: "A model name from docs.claude.com." },
  // The keys. Each is saved by Rust, locked with Windows DPAPI: only this Windows user on this PC can read it. It is not in the backup file and the page can never read it back.
  { id: "engineKey_openrouter", section: "engine", group: "API keys", label: "OpenRouter key", kind: "text", default: "", control: "key", help: "Locked on this PC. Paste it, press Add. You can add several: when one is out of tokens, the next one is used." },
  { id: "engineKey_tmdb", section: "engine", group: "API keys", label: "TMDB key (movies and series)", kind: "text", default: "", control: "key" },
  { id: "engineKey_groq", section: "engine", group: "API keys", label: "Groq key", kind: "text", default: "", control: "key" },
  { id: "engineKey_gemini", section: "engine", group: "API keys", label: "Gemini key", kind: "text", default: "", control: "key" },
  { id: "engineKey_openai", section: "engine", group: "API keys", label: "OpenAI key", kind: "text", default: "", control: "key" },
  { id: "engineKey_claude", section: "engine", group: "API keys", label: "Claude key", kind: "text", default: "", control: "key" },
  // Subtitles (task 103, E4a): the words the engine says show at the bottom of the screen like a film's subtitles.
  { id: "subtitlesMode", section: "engine", group: "Subtitles", label: "Subtitles", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "When Islet has to say something, the words show at the bottom of the screen like the subtitles of a film, then fade out. Off = nothing is shown (Islet still does what you asked)." },
  { id: "subtitlesSeconds", section: "engine", group: "Subtitles", label: "Stay on screen for", kind: "number", default: 3, min: 1, max: 20, step: 1, unit: "sec", help: "How long the subtitle stays after the last word." },
  { id: "subtitlesSize", section: "engine", group: "Subtitles", label: "Letter size", kind: "number", default: 22, min: 12, max: 48, step: 1, unit: "px", help: "The size of the letters of the subtitle." },
  { id: "subtitlesBottom", section: "engine", group: "Subtitles", label: "Distance from the bottom", kind: "number", default: 64, min: 0, max: 400, step: 2, unit: "px", help: "The empty space between the subtitle and the bottom edge of the screen." },
  // Translation card (task 141): the card on the island that shows a translation you asked for by voice.
  { id: "translateEnabled", section: "engine", group: "Translation", label: "Translation by voice", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Off = the translation card and the interpreter are not offered to the AI." },
  { id: "interpreterEnabled", section: "engine", group: "Translation", label: "Interpreter mode", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Off = translation mode (every sentence translated) is not offered." },
  { id: "translateSeconds", section: "engine", group: "Translation", label: "Card stays for", kind: "number", default: 20, min: 0, max: 120, step: 1, unit: "sec", help: "How long the translation card stays on the island. 0 = until you close it with the cross." },
  { id: "translateShowOriginal", section: "engine", group: "Translation", label: "Show the original text", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows the words you translated in small letters under the translation." },
  { id: "translateModeA", section: "engine", group: "Translation", label: "Interpreter: first language", kind: "choice", default: "English", options: [{ value: "English", label: "English" }, { value: "French", label: "French" }, { value: "Spanish", label: "Spanish" }, { value: "German", label: "German" }, { value: "Italian", label: "Italian" }, { value: "Portuguese", label: "Portuguese" }, { value: "Arabic", label: "Arabic" }], help: "Used when you only say translation mode, without naming languages." },
  { id: "translateModeB", section: "engine", group: "Translation", label: "Interpreter: second language", kind: "choice", default: "Arabic", options: [{ value: "English", label: "English" }, { value: "French", label: "French" }, { value: "Spanish", label: "Spanish" }, { value: "German", label: "German" }, { value: "Italian", label: "Italian" }, { value: "Portuguese", label: "Portuguese" }, { value: "Arabic", label: "Arabic" }], help: "Every sentence you say is translated into the other language of the pair." },
  { id: "translateModeKeepCard", section: "engine", group: "Translation", label: "Interpreter: keep the card", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = the card stays on the island until you say stop translating. Off = it goes away after the usual time." },
  { id: "translateSize", section: "engine", group: "Translation", label: "Letter size", kind: "number", default: 18, min: 14, max: 30, step: 1, unit: "px", help: "The size of the letters of the translation." },
  // Voice (task 103, E4b): hold the Right Ctrl key and talk; the sound goes to a Whisper service (Groq or OpenAI, with the key from the API keys above) and the words go to the engine.
  { id: "voiceMode", section: "engine", group: "Voice", label: "Push to talk", kind: "choice", default: "ptt", options: [{ value: "ptt", label: "Hold Right Ctrl" }, { value: "off", label: "Off" }], help: "Hold the RIGHT Ctrl key, say what you want, let go. The microphone is only open while the key is held. Off = the key does nothing." },
  { id: "voiceService", section: "engine", group: "Voice", label: "Speech to text", kind: "choice", default: "groq", options: [{ value: "groq", label: "Groq (Whisper, fast)" }, { value: "openai", label: "OpenAI (Whisper)" }, { value: "parakeet", label: "Parakeet (offline, this PC)" }], help: "Which service turns your voice into words. Groq and OpenAI use the key from the API keys above and receive your voice only while you record. Parakeet runs on this PC, sends no sound, and is also used when the other one cannot be reached." },
  // Engine behaviour (task 103, E7): the fast path.
  { id: "engineFastPath", section: "engine", group: "Brain", label: "Fast commands", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Plain commands like pause, next song, mute or volume 40 run at once without asking the AI (instant, free, no internet). Off = everything goes to the AI." },
  // Whether the model may copy the text selected in another app (tool selected_text).
  { id: "engineSelectedText", section: "engine", group: "Brain", label: "Selected text by voice", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = you can say translate what I selected: Islet copies the selection, then puts your clipboard text back. Off = the AI cannot read your selection." },
  // Whether the model may read the names of the buttons of the window in front (tool screen_controls). Off at first: those names go to the AI provider.
  { id: "engineScreenPress", section: "engine", group: "Brain", label: "Press buttons on screen", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = the AI can press a button in the app in front when you ask. Unless it is plainly harmless (play, pause, back...), a card on the island asks you to Allow it first." },
  // The new way of pressing (the whole safety check). Off until the user has tried it.
  { id: "engineCheckedPress", section: "engine", group: "Brain", label: "Press buttons: new checked way", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Test. Needs 'Press buttons on screen' On. On = a press goes through the new safety check: a card asks you to Allow every press, and the screen is checked before and after. It may move your mouse to click." },
  { id: "engineScreenTask", section: "engine", group: "Brain", label: "Screen tasks: look and act", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Test. On = Islet may send pictures of your whole screen to your AI provider and do several steps. Opensky > Ask before decides when a card asks you to Allow. Needs a model that reads images." },
  // Set by the "Always" button on the Allow card; turn it Off here to be asked again.
  { id: "engineAlwaysAllow", section: "engine", group: "Brain", label: "Always allow", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = no Allow card before the AI presses or types. Risky ones (pay, delete, send, run) still ask." },
  { id: "engineScreenNames", section: "engine", group: "Brain", label: "Screen tasks: share button names", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = screen tasks also send your AI provider the names of the buttons and fields in the window, so it can pick one by name. Works only with screen tasks On." }, // opt-in, like Opensky
  { id: "engineScreenType", section: "engine", group: "Brain", label: "Type on screen", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = the AI can type text, passwords too, into a field of the app in front when you ask. A card on the island asks you to Allow it every time. What you say or type to the AI, a password included, is sent to your AI provider." },
  { id: "engineScreenControls", section: "engine", group: "Brain", label: "Read buttons on screen", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = the AI can read the names of the buttons, links and fields of the app in front (never password fields, nothing is clicked). Those names are sent to your AI provider." },
  // ---- Opensky's other settings (app/settings.js), on the Brain page. Saved, but nothing reads them yet. ----
  { id: "skySpeed", section: "engine", group: "Opensky", label: "Speed", kind: "choice", default: "normal", options: [{ value: "normal", label: "Normal" }, { value: "fast", label: "Fast" }], help: "Fast uses more of your plan. Saved only: not connected yet." }, // Opensky's "Speed" setting
  { id: "skyLive", section: "engine", group: "Opensky", label: "Live conversation", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Your voice and screen go to the AI while you talk. Saved only: not connected yet." }, // Opensky's "Live conversation" setting
  { id: "skyLanguage", section: "engine", group: "Opensky", label: "Language", kind: "choice", default: "auto", options: [{ value: "auto", label: "Automatic" }, { value: "en", label: "English" }, { value: "fr", label: "French" }, { value: "ar", label: "Arabic" }, { value: "es", label: "Spanish" }, { value: "de", label: "German" }, { value: "it", label: "Italian" }, { value: "pt", label: "Portuguese" }], help: "The language you speak, for Groq and OpenAI. Automatic also works." }, // Opensky's "Language" setting
  { id: "skyListenOpen", section: "engine", group: "Opensky", label: "Start listening when Islet opens", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "The microphone opens with Islet. Saved only: not connected yet." }, // Opensky's "Start listening when Islet opens" setting
  { id: "skyWake", section: "engine", group: "Opensky", label: "Start with Hey Opensky", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Say it to begin without touching anything. Saved only: not connected yet." }, // Opensky's "Start with Hey Opensky" setting
  { id: "skyAsk", section: "engine", group: "Opensky", label: "Ask before", kind: "choice", default: "matters", options: [{ value: "matters", label: "Only when it matters" }, { value: "every", label: "Every click and keystroke" }, { value: "never", label: "Never" }], help: "When you must approve a step of a screen task. Never = no questions at all." }, // Opensky's "Ask before" setting
  { id: "skyShow", section: "engine", group: "Opensky", label: "Show Islet in", kind: "choice", default: "tray", options: [{ value: "tray", label: "Tray" }, { value: "taskbar", label: "Taskbar" }, { value: "both", label: "Both" }], help: "Where the app can be found. Saved only: not connected yet." }, // Opensky's "Show Islet in" setting
  { id: "skyLogin", section: "engine", group: "Opensky", label: "Open at login", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Starts with Windows. Works in the built app, not in a development run." }, // Opensky's "Open at login" setting
  { id: "skyInstructions", section: "engine", group: "Opensky", label: "Instructions", kind: "text", default: "", maxLength: 2000, help: "How the AI should work with you. Used by screen tasks." }, // Opensky's "Instructions" setting
  { id: "skyScreen", section: "engine", group: "Opensky", label: "Screen to share until you quit", kind: "choice", default: "auto", options: [{ value: "auto", label: "The screen I'm using" }, { value: "main", label: "Main screen" }], help: "Which screen the AI sees. Saved only: not connected yet." }, // Opensky's "Screen to share until you quit" setting
  { id: "skyOneWindow", section: "engine", group: "Opensky", label: "One window only", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Screen tasks send the AI a picture of only the app you were in, the rest black. No opening apps or shortcuts then." }, // Opensky's "One window only" setting
  { id: "skySlow", section: "engine", group: "Opensky", label: "Slower mouse", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "So you can follow along. Used by screen tasks." }, // Opensky's "Slower mouse" setting
  { id: "skyUpdates", section: "engine", group: "Opensky", label: "Check for updates every day", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Looks for a new version once a day. Saved only: not connected yet." }, // Opensky's "Check for updates every day" setting
  { id: "voiceShowHeard", section: "engine", group: "Voice", label: "Show what I said", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows the words that were understood as a subtitle, so you can see when the microphone heard something wrong." },
  // Where Listening / Thinking / Dictating / Writing show.
  { id: "voiceLiveWords", section: "engine", group: "Voice", label: "Words on the pill while you talk", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows what you said so far every 2 seconds. Sends extra requests, so a free key can hit its limit." },
  { id: "voiceStatusPlace", section: "engine", group: "Voice", label: "Listening and Thinking show", kind: "choice", default: "island", options: [{ value: "island", label: "On the island" }, { value: "subtitles", label: "As subtitles" }], help: "Where Islet shows that it is listening, thinking, dictating or writing. An open island always uses subtitles." },
  // Dictation (task 142): the key, and the AI clean-up.
  { id: "dictationKey", section: "engine", group: "Dictation", label: "Dictation key", kind: "choice", default: "lalt", options: [{ value: "lalt", label: "Hold Left Alt" }, { value: "f9", label: "Hold F9" }, { value: "off", label: "Off" }], help: "Hold the key in any app, talk, let go: the words are written where the cursor is. Tap twice for hands-free, tap once to finish. Esc cancels. Uses the Speech to text service above." },
  { id: "dictationPolish", section: "engine", group: "Dictation", label: "Tidy up with AI", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = the AI removes um and repeats and applies corrections like nine, no, ten. Off = the words exactly as heard (a little faster)." },
  { id: "dictationCorrections", section: "engine", group: "Dictation", label: "Apply self-corrections", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Nine, no, ten is written as ten. Needs Tidy up with AI." },
  { id: "dictationLists", section: "engine", group: "Dictation", label: "Spoken lists and new lines", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Say new line, or a list, and it is laid out that way. Needs Tidy up with AI." },
  { id: "dictationHandsFree", section: "engine", group: "Dictation", label: "Hands-free by double tap", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Tap the key twice to keep listening, tap once to finish." },
  { id: "dictationEsc", section: "engine", group: "Dictation", label: "Esc cancels", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Esc throws the dictation away." },
  { id: "dictationStatus", section: "engine", group: "Dictation", label: "Show dictation status", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows Dictating and Writing while you dictate." },
  { id: "dictationLive", section: "engine", group: "Dictation", label: "Live words while you talk", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Shows the words so far on the pill every 3 seconds. Sends extra requests, so a free key can hit its limit." },
  { id: "dictationKeepClipboard", section: "engine", group: "Dictation", label: "Keep my clipboard", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = what you had copied is put back after writing. Off = the dictated words stay on the clipboard." },
  { id: "dictationIfMoved", section: "engine", group: "Dictation", label: "If you changed window", kind: "choice", default: "copy", options: [{ value: "copy", label: "Copy only" }, { value: "paste", label: "Write anyway" }], help: "Copy only = the words go to the Clipboard tab. Write anyway = they are written in the window now in front." },
  { id: "listenEnabled", section: "engine", group: "Listen and summarize", label: "Summarize what I hear", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Say summarize what I am hearing. Only the PC's sound is recorded, then sent to your speech service and AI provider. Nothing is saved." },
  { id: "listenSeconds", section: "engine", group: "Listen and summarize", label: "Listen for", kind: "choice", default: "60", options: [{ value: "30", label: "30 sec" }, { value: "60", label: "1 min" }, { value: "180", label: "3 min" }, { value: "300", label: "5 min" }], help: "Used when you do not say how long. You can always press Summarize now." },
  { id: "statsEnabled", section: "engine", group: "PC stats and speed", label: "PC stats by voice", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Say how is my PC: processor, memory, disk and time since start." },
  { id: "speedTestEnabled", section: "engine", group: "PC stats and speed", label: "Speed test by voice", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Say run a speed test. It asks Cloudflare and uses up to about 35 MB of data." },
  { id: "statsSeconds", section: "engine", group: "PC stats and speed", label: "Card stays for", kind: "number", default: 20, min: 5, max: 120, step: 1, unit: "sec", help: "How long a finished result stays on the island." },
  { id: "memoryEnabled", section: "engine", group: "Memory", label: "Memory", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "On = you can say remember that ..., and the AI gets the list with every question. The list is kept on this PC and sent to your AI provider." },
  { id: "memoryChip", section: "engine", group: "Memory", label: "Show a chip", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "A small note on the island when something is remembered or forgotten." },
  { id: "memoryMax", section: "engine", group: "Memory", label: "Keep at most", kind: "choice", default: "100", options: [{ value: "50", label: "50" }, { value: "100", label: "100" }, { value: "200", label: "200" }], help: "A full list drops the oldest one that is not pinned." },
  { id: "memoryList", section: "engine", group: "Memory", label: "What is remembered", kind: "text", default: "", control: "memory" },
  { id: "dictationHistory", section: "engine", group: "Dictation history", label: "Keep a history", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "The words you dictated, kept on this PC only." },
  { id: "dictationHistoryDays", section: "engine", group: "Dictation history", label: "Keep history for", kind: "choice", default: "30", options: [{ value: "7", label: "7 days" }, { value: "30", label: "30 days" }, { value: "90", label: "90 days" }, { value: "0", label: "Forever" }], help: "Older entries are removed. At most 200 are kept." },
  { id: "dictationStats", section: "engine", group: "Dictation history", label: "Count statistics", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "How many dictations, words and minutes." },
  { id: "dictationLog", section: "engine", group: "Dictation history", label: "History", kind: "text", default: "", control: "dictlog" },
  // Island output (task 139, P1): the small chip on the island that says what the engine just did ("Timer set", "Added to your list" ...).
  { id: "doneSound", section: "engine", group: "Island output", label: "Done sound", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Two soft notes when the voice engine finishes doing something (opens an app, plays a song, sets a timer ...). Questions stay silent." },
  { id: "doneSoundVolume", section: "engine", group: "Island output", label: "Done sound volume", kind: "number", default: 50, min: 10, max: 100, step: 10, unit: "%", help: "How loud the two notes are. Windows volume applies too." },
  { id: "engineChipMode", section: "engine", group: "Island output", label: "Done chip", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "When the voice engine does something with the island (sets a timer, adds to your list ...), the island shows a small chip with an icon and a short word. Off = no chip (Islet still does it)." },
  { id: "engineChipSeconds", section: "engine", group: "Island output", label: "Done chip stays for", kind: "number", default: 2, min: 0.5, max: 8, step: 0.5, unit: "sec", help: "How long the chip stays on the island." },
  // WhatsApp (task 147): off until you want it. The panel under it shows the QR code and Log out.
  { id: "voiceViews", section: "engine", group: "Island output", label: "Views for answers", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "PC, disk, weather, battery, lists and sums are drawn on the island." },
  { id: "voiceViewSeconds", section: "engine", group: "Island output", label: "View stays for", kind: "number", default: 12, min: 4, max: 60, step: 1, unit: "sec", help: "A click closes it sooner." },
  { id: "netViewSeconds", section: "engine", group: "Island output", label: "Network graphs stay for", kind: "number", default: 30, min: 5, max: 120, step: 5, unit: "sec", help: "How long the live download and upload graphs stay. A click closes them sooner." },
  { id: "topAppsCount", section: "engine", group: "Island output", label: "Top apps shown", kind: "number", default: 4, min: 2, max: 6, step: 1, help: "How many apps the CPU and GPU lists show." },
  { id: "prayerMethod", section: "engine", group: "Island output", label: "Prayer times country", kind: "choice", default: "auto", options: [{ value: "auto", label: "Automatic" }, { value: "19", label: "Algeria" }, { value: "5", label: "Egypt" }, { value: "12", label: "France" }, { value: "20", label: "Indonesia" }, { value: "7", label: "Iran" }, { value: "23", label: "Jordan" }, { value: "9", label: "Kuwait" }, { value: "17", label: "Malaysia" }, { value: "21", label: "Morocco" }, { value: "1", label: "Pakistan" }, { value: "22", label: "Portugal" }, { value: "10", label: "Qatar" }, { value: "14", label: "Russia" }, { value: "4", label: "Saudi Arabia" }, { value: "11", label: "Singapore" }, { value: "18", label: "Tunisia" }, { value: "13", label: "Turkey" }, { value: "16", label: "United Arab Emirates" }, { value: "2", label: "USA and Canada" }, { value: "3", label: "Other (World League)" }], help: "Whose official calculation to use. Automatic picks by your place. The place itself is the Weather city." },
  { id: "whatsappEnabled", section: "whatsapp", group: "WhatsApp", label: "WhatsApp", kind: "choice", default: "off", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Links Islet to your WhatsApp like WhatsApp Web. Unofficial: WhatsApp does not allow other apps, so there is a small risk for your account." },
  { id: "whatsappNotify", section: "whatsapp", group: "Messages", label: "Show new messages", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "A new message shows on the island; click it to reply. Muted chats stay quiet when the phone tells us they are muted." },
  { id: "whatsappShowText", section: "whatsapp", group: "Messages", label: "Show the text", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "Off = only the name, until you click." },
  { id: "whatsappSeconds", section: "whatsapp", group: "Messages", label: "Message stays for", kind: "number", default: 6, min: 2, max: 30, step: 1, unit: "sec", help: "Resting the cursor on it keeps it." },
  { id: "whatsappPhoto", section: "whatsapp", group: "Messages", label: "Photos and videos", kind: "choice", default: "on", options: [{ value: "on", label: "On" }, { value: "off", label: "Off" }], help: "A photo or video message gets an eye button that opens it under the island." },
  { id: "whatsappLink", section: "whatsapp", group: "WhatsApp", label: "Link with your phone", kind: "text", default: "", control: "whatsapp" },
];

// Look up one setting by its id. Returns undefined if there is no setting with that id.
export function findSetting(id: string): Setting | undefined {
  // Walk through the list and give back the first entry whose id matches.
  return SETTINGS.find((setting) => setting.id === id);
}

// All the settings of one section, in page order. The settings window uses this to fill the right side when you click a sidebar entry.
export function settingsOf(sectionId: string): Setting[] {
  // Keep only the entries that belong to this section.
  return SETTINGS.filter((setting) => setting.section === sectionId);
}

// A fresh object with every setting set to its default, for example { openWidth: 420, look: "attached", ... }. Used when nothing is saved yet and for "reset all".
export function defaultValues(): Record<string, SettingValue> {
  // Start with an empty object.
  const values: Record<string, SettingValue> = {};
  // Put every setting's default into it, under the setting's id.
  for (const setting of SETTINGS) values[setting.id] = setting.default;
  // Give the finished object back.
  return values;
}

// Check one value for one setting and return a safe value: numbers are kept inside min and max, choices must be one of the allowed options. Anything that makes no sense (wrong kind, not a number) becomes the default. Saved files and typed input go through this, so a broken value can never reach the island.
export function cleanValue(setting: Setting, value: unknown): SettingValue {
  // A number setting.
  if (setting.kind === "number") {
    // If it is not a real finite number, use the default.
    if (typeof value !== "number" || !Number.isFinite(value)) return setting.default;
    // Never below the minimum (when there is one).
    const atLeast = setting.min === undefined ? value : Math.max(setting.min, value);
    // Never above the maximum (when there is one).
    return setting.max === undefined ? atLeast : Math.min(setting.max, atLeast);
  }
  // A text setting: any piece of text is fine, but only the text itself (not a number), cut to 200 characters, with spaces at both ends removed (a pasted id often carries a stray space).
  if (setting.kind === "text") {
    // Not text: use the default.
    if (typeof value !== "string") return setting.default;
    // Trim the spaces and cut the length so a huge paste can never reach the saved file.
    return value.trim().slice(0, setting.maxLength ?? 200);
  }
  // A choice setting: the value must be text that matches one of the allowed options, otherwise use the default.
  const allowed = setting.options?.some((option) => option.value === value);
  // Give the value back when it is allowed, the default when it is not.
  return allowed ? (value as string) : setting.default;
}
