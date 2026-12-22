// index.ts: loads every engine tool file of the page (task 139). Importing a file registers its actions with the bridge (engineActions.ts). Each step of task 139 adds ONE line here; the matching rows are in the PAGE_DEFS table of src-tauri/src/enginepage.rs.

// P2: timers, stopwatch / pomodoro, alarms and reminders.
import "./time";

// P3: to-do and named lists.
import "./todo";

// P4: Shazam by voice.
import "./shazam";

// P5: calendar events.
import "./calendar";

// P6: clipboard (read what was copied, put a result back).
import "./clipboard";

// P7: recording with OBS (start, stop, pause, status).
import "./record";

// P8: wallpaper (next, previous, random, stop the live one).
import "./wallpaper";

// P9: the island itself (open, close, tabs, game mode, look).
import "./island";

// P10: the volume of one app (Spotify, Chrome ...).
import "./appvolume";

// P11: weather and quick math.
import "./weather";
import "./math";

// P12: windows and desktop control (minimize, snap, lock ...).
import "./windows";

// Search result cards.
import "./search";

// Translation card (task 141).
import "./translate";

// Memory: remember, list, forget (task 143).
import "./memory";

// Summarize what the PC is playing (task 144).
import "./listen";

// PC stats and the speed test (task 145).
import "./stats";

// Prayer times with a countdown.
import "./prayer";

// Live network speed graphs.
import "./network";

// The apps using the processor and graphics card most.
import "./topapps";
