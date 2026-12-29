# SETTINGS.md: the running list of settings

The settings menu is built together with the features, not at the end. Every time a feature adds a choice, the setting is added HERE first, then built in the same step as the feature.

## Principles (proposed, to confirm)
1. A feature and its settings are built in the same step.
2. A setting is written ONCE in a list (a "registry"): id, label, type (number / on-off / choice), default, min and max, and what to do when it changes. The menu is drawn from that list, so a new setting is one new entry, not new menu code.
3. Changes apply live (you see the island change while you move a slider). They are saved and restored on the next start. Every setting has "reset to default".

Status: NOW = already exists in the code as a fixed number, so it can become a setting at once. PLANNED = comes with a planned feature. IDEA = might be nice, not decided.

## Look and size
| Setting | Type | Default | Status |
|---|---|---|---|
| Open size (width, height) | two numbers | 420 x 180 | NOW (setSize already does it) |
| Closed size (width, height) | two numbers | 200 x 36 | NOW |
| Open corner roundness | number | 32 | NOW (--notch-open-r) |
| Gap from the top edge (floating look) | number | 10 | NOW (--notch-gap) |
| Look: attached notch / floating pill | choice | floating | PLANNED (Phase 6) |
| Island colour | colour | black | IDEA (--notch-bg) |

## Motion
| Setting | Type | Default | Status |
|---|---|---|---|
| Bounce amount (damping) | number | 26 | NOW |
| Speed (stiffness) | number | 300 | NOW |
| Reduce motion (no bounce, instant) | on / off | off | IDEA (accessibility) |

## Behaviour
| Setting | Type | Default | Status |
|---|---|---|---|
| Open with: click / hover | choice | click | IDEA |
| Close when clicking outside | on / off | off | IDEA |
| Close by itself after N seconds | number | never | IDEA |
| Keyboard shortcut to open / close | key | none | IDEA |

## Tabs
| Setting | Type | Default | Status |
|---|---|---|---|
| Which tabs are on (one switch per tab; at least one always stays on) | on / off each | all on | NOW (tabOn_home, tabOn_timer; setTabOptions in tabs.ts) |
| Dock on / off (it also hides by itself when fewer than two tabs are on) | choice | on | NOW (tabsDock; html data-dock in tabs.css, clickthrough.ts stops reporting its rectangle) |
| Tab order | order | Clock, Timer | IDEA |
| Start tab (the tab shown when the app starts; if it is off, the first tab that is on). "Last used" is not built | choice | home | NOW (tabStart; applied in main.ts before initTabs) |
| What the closed pill shows (nothing / time / active tab icon) | choice | to decide | PLANNED |

## Home tab: widgets (there is no Clock tab; the clocks are tiles on Home, settings in Settings > Home)
| Setting | Type | Default | Status |
|---|---|---|---|
| 12-hour / 24-hour (digital clock widget; the Timer's "Rings at" follows it) | choice | 24 | NOW (clockFormat) |
| Show seconds (digital clock digits and analog second hand) | on / off | on | NOW (clockSeconds) |
| Clock style (digits and face / digits only / face only) | - | - | REMOVED 2026-12-11: replaced by ONE Clock widget: small = digital time, medium / big = analog face |
| Which widgets are on Home and where (4 x 2 grid; Edit button: drag, red minus; "+ Add widget" list) | layout | clock, calendar | NOW (saved in localStorage "islet-home-layout", src/home/layout.ts; not a settings-window entry on purpose, it is edited on Home itself) |
| Widgets so far (2026-12-11, merged): Clock (small digital 1x1 / medium analog 2x2 / big analog + time and date 4x2), Calendar (small = date look 1x1 / medium month 2x2 / big month + today 4x2, Monday first), Music (small cover 1x1 / medium 2x2 / big 3x2; the time line look follows Settings > Music > Music tab: time line) | - | - | NOW |
| Calendar: week starts on Monday / Sunday | choice | Monday | IDEA |
| Date widget: format (weekday + day month) | choice | long | IDEA |
| Time zone | choice | this PC | IDEA |
| Reset Home layout to the default | button | - | IDEA |

## Timer tab
| Setting | Type | Default | Status |
|---|---|---|---|
| Default duration | number | 25 min | NOW (timerMinutes; the timer starts with it and the round button goes back to it) |
| Sound when it ends (on / off, which sound) | choice | on | PLANNED |
| Show a Windows notification when it ends | on / off | on | IDEA |
| Show the countdown on the closed pill while it runs | on / off | on | PLANNED |

## Window (from Phase 7)
| Setting | Type | Default | Status |
|---|---|---|---|
| Which monitor | choice | main | IDEA |
| Move left / right from the centre | number | 0 | IDEA |
| Always on top | on / off | on | IDEA |
| Start with Windows | on / off | off | IDEA |

## General and developer
| Setting | Type | Default | Status |
|---|---|---|---|
| Show the frame-rate readout (fps) | on / off | on in dev | NOW (the #fps box) |
| Reset one setting / reset all | button | | PLANNED |
| Export / import settings | button | | IDEA |
| Language | choice | English | IDEA |

## Open questions for the settings
- Where does the menu live: a tab inside the island, a panel under it, or its own window? (see PLAN.md, Open questions)
- Saved where: the browser's storage now, a file on disk later with Tauri.
## Idle looks (added 2026-12-09)
| Setting | Type | Default | Status |
|---|---|---|---|
| Minutes of idle before the island shrinks to the mini pill | number | 3 minutes | NOW (idleDelayMs in notch.ts, setIdleDelay) |
| Mini pill size (width, height) | two numbers | about 70 x 30 | NOW (--notch-mini-w / --notch-mini-h, setSize("mini", w, h)) |
| Wake the mini pill by: hover (fixed for now) | choice | hover | NOW (wake() in notch.ts) |
| Idle look: small pill (mini) or hidden (hold the cursor on the top edge to bring it back) | choice | mini | NOW (idleLook in settings.ts, setIdleLook / setEdgeTouch in notch.ts, "edge-touch" event from main.rs) |
| Click-through on the empty part of the window | on / off | on | IDEA (Phase 8 built it always on) |
| Idle-full parts: Clock, Date, Battery, Weather, each left / middle / right / off + its own style (pill width is automatic) | choices | clock left, date middle, battery right, weather off | NOW (idle.ts, settings.ts Idle section, setClosedAutoWidth in notch.ts) |
| Date format | choice | to decide | IDEA |
| Shrink to the mini pill at all | on / off | on | IDEA |

## Pop-ups (added 2026-12-09)
| Setting | Type | Default | Status |
|---|---|---|---|
| Volume pop-up on / off | choice | on | NOW (volumeEnabled, src/popups/volume.ts) |
| Volume pop-up stays for (seconds) | number | 1.5 | NOW (volumeSeconds) |
| Brightness pop-up on / off | choice | on | NOW (brightnessEnabled, src/popups/brightness.ts) |
| Brightness pop-up stays for (seconds) | number | 1.5 | NOW (brightnessSeconds) |
| Bluetooth pop-up on / off | choice | on | NOW (bluetoothEnabled, src/popups/bluetooth.ts) |
| Bluetooth pop-up stays for (seconds) | number | 2.5 | NOW (bluetoothSeconds) |
| Caps Lock pop-up on / off | choice | on | NOW (lockKeysEnabled, src/popups/lockkeys.ts) |
| Caps Lock pop-up stays for (seconds) | number | 1.5 | NOW (lockKeysSeconds) |
| Notifications on / off | choice | on | NOW (notificationsEnabled, src/popups/notifications.ts) |
| Each notification stays for (seconds) | number | 4 | NOW (notificationsSeconds) |
| Notification queue length / drop time (5 / 60 s, fixed for now) | numbers | 5 / 60 | IDEA |
| Which apps may show (per-app on / off) | list | all | IDEA |
| Downloads on / off | choice | on | NOW (downloadsEnabled, src/popups/downloads.ts) |
| Finished download stays for (seconds) | number | 2.2 | NOW (downloadsSeconds) |
| Extra folders to watch for downloads (besides Windows Downloads) | list | none | IDEA |
| Show the total size and percent (needs reading the browser's history) | on / off | off | IDEA (step H4) |
| Volume pop-up size / style | numbers | 250 x 40 | IDEA |


## Game mode (added 2026-12-09)
| Setting | Type | Default | Status |
|---|---|---|---|
| Game mode on / off (also pauses Caps Lock watching while a game runs) | choice | on | NOW (gameModeEnabled, src/popups/gamemode.ts) |
| Show FPS | choice | on | NOW (gameModeFps) |
| Show CPU | choice | on | NOW (gameModeCpu) |
| Show GPU (with temperature, NVIDIA only) | choice | on | NOW (gameModeGpu) |
| Show RAM | choice | on | NOW (gameModeRam) |
| The list of games: switch one off, remove one, add a program by hand | list | filled by the scan | NOW (src/gameList.ts, src/gamesPanel.ts) |
| Scan for games (first start runs it by itself; the button only adds new games) | button | | NOW (scan_games in gamescan.rs) |
| Colour steps (amber from 70, red from 90 percent; temperature 75 / 85) | numbers | 70 / 90 | IDEA (fixed for now) |
| Which part order / compact look | choice | FPS, CPU, GPU, RAM | IDEA |

## Discord (added 2026-12-10)
| Setting | Kind | Default | Status |
|---|---|---|---|
| Application (client) ID of your Discord developer app | text | Islet's own app | NOW (discordClientId; used from step J3b OAuth) |
| Voice pill on / off | choice | on | NOW (discordPill; shows who is in your voice channel: green ring = speaking, dim = muted) |
| Hover buttons on / off | choice | on | NOW (discordButtons; with the cursor on the voice pill the channel name makes room for mute, deafen, leave) |
| Buttons (mute / deafen / leave), max avatars count | choice / number | | IDEA (J6) |

## Music (added 2026-12-10)
| Setting | Kind | Default | Status |
|---|---|---|---|
| Music pill on / off | choice | on | NOW (musicPill; album picture + "Title · Artist" + wave while any app plays) |
| Music only (hide videos) | choice | on | NOW (musicOnly) |
| Music tab: app icon on the cover | choice | on | NOW (musicAppIcon) |
| Music pill: app icon on the cover | choice | off | NOW (musicPillAppIcon) |
| Show browsers | choice | on | NOW (musicBrowsers) |
| Per-app list (every app that ever played, switch single apps off; browsers as a group) | list | all on | NOW (musicList.ts, musicPanel.ts) |
| Placement of art / wave / text: PREVIEW PILL in Settings > Music, drag the parts to left / middle / right or out to remove (no drop-downs) | drag and drop | art left, text middle, wave right | NOW (musicArtPlace, musicTextPlace, musicWavePlace) |
| Album art style: plain cover / cover with a record sliding out behind it (spins, slides back in when paused) / round record with the cover as its label (spins) | choice | plain cover | NOW (musicArtStyle = rounded / sleeve / label; pill reads data-art) |
| Wave style: bars (middle) / equalizer (bottom, thin, faster) / flowing sine line / pulse (breathing dot with ripples) | choice | bars | NOW (musicWaveStyle = bars / equalizer / sine / pulse; pill reads data-wave) |
| Center text = song name / lyrics / nothing; lyrics: whole line / word by word / word by word with dim line | choices | song name | PLANNED (M5) |
- Music > Text shows (musicText): Song name | Lyrics (built, M5e). Default Lyrics since 2026-12-16 (with Music tab buttons = White play button and time line = Flowing wave, the user's pick).
- Music > Lyrics style (musicLyricStyle): Whole line | Word by word | Word by word, dim line (built, M5f).
- Music > Lyrics style also has 'Word by word, pill grows'. Music > Guess word timing (musicLyricGuess): On | Off.

- Music > Wave and line colours (tabMusicWaveColour): White | Colour of the cover (default, built 2026-12-16). tabs/coverColour.ts picks TWO strong colours from the cover (hue vote on a 32 x 32 copy; one colour family = a lighter neighbour as partner); they glide in about half a second; grey / black / white covers keep everything white. With the cover colours: musicWave.ts draws 3 layers, a glowing crest, a playhead at the song position and a beat flash + ring + sparkles (beat = sound level well above its own average); musicLine.ts uses a drifting gradient + glow (wavy look also reacts to the sound, has a second thin wave and a glowing thumb); music.css lyric glow uses --mt-accent. Also (same setting): musicAura.ts = drifting colour blobs behind the tab; the cover glows + swells and the play button glows at a beat (--mt-beat / --mt-level).
- Music > Wave along the bottom edge (tabMusicWave): On | Off (built, task 41). A soft white mountain wave at the bottom of the Music tab; it follows the speaker's real loudness. Ideas not built: wave in the cover's colour, wave height, wave on other tabs.
- Shazam widget (Home, task 62 step E, 2026-12-11): DONE = Settings > Home > 'Shazam: find songs' (manual / automatic: each new song once, at least 90 s apart, only while a player reports a playing song; Rust asks the media session first) and 'Shazam: listening time' (5 to 12 s, default 10). Ideas left: cover for session songs, history size.
- Music tab look per theme (task 120, 2026-12-20, NO new setting: it follows Settings > Theme by itself). Black = aurora + solid hills as before. Glass = crystal: faint colour aura, see-through wave ribbons with a thicker glowing crest, glass-rim cover, glass play button, dark halo under lyrics / names. Frost = black top, colour only in the lower half (aura mask), pastel mist wave, icy cover rim and play button. Code: music.css (html[data-theme=...]), musicAura.ts + musicWave.ts (LOOKS tables). Needs the real glass capture to judge.
- Music pill look per theme (task 121, 2026-12-20, NO new setting: it follows Settings > Theme). Black = as before. Glass = faint colour wash, glass-rim cover, dark halo under the words, softly glowing bars. Frost = colour only in the lower half (mask on .mu-wash), icy cover rim, pastel words and bars. Code: popups/pillWash.ts (LOOKS table) + style.css (html[data-theme=...] #music-popup). Side pills (.mu-side) not changed. Needs the real glass capture to judge.
- Music pill colour wash (the see-through colour layer behind the pill, pillWash.ts) is OFF on every theme since task 122 (style.css: .mu-wash display: none; delete that to bring it back). A setting for it was NOT added (not asked). The Music tab ignores jump-clicks (lyric line, time line, record) for 0.8 s after it appears, so the click that opens the island cannot move the song.
- Music > Music tab: colour background (tabMusicBackdrop): Soft blobs (default) | Lyra glow | None (built, task 123, 2026-12-20). Lyra glow = black card with big soft glows in the cover colours (glowLook.ts), drifts, swells with the sound and at a beat, weaker in Glass, still when Windows asks for less motion. Needs "wave and line colours" = cover.
- Music > Music pill: colour glow (musicPillGlow): Off (default, plain) | Soft blobs | Lyra glow (built, task 123). The same drawing as the tab, behind the CLOSED pill, cut to the island shape and the water edge (pillWash.ts). It replaces the old flat wash of task 122; the sound feed runs only while the glow is on screen.
- Island > Island shadow (islandShadow): On (default) | Off (built, task 124, 2026-12-20). A soft dark drop-shadow under the black island and pill (filter on #notch-shape path, style.css). Black theme only; gone while the island hides.
- Island > Dock drop (dockDrop): On (default) | Off (built, task 127, 2026-12-20). The dock under the open island drops out of the island like a drop of water with a little bounce (src/dockWater.ts spring writes --dock-drop, tabs.css reads it); Off = a plain slide without bounce; Windows "less motion" = it just appears. Step B (built): in the black theme a thin black neck joins island and dock while it drops and thins until it snaps (blackSwell.ts neckPath); Off or another theme = no neck.
- Music > Music tab: dock takes the cover colours (tabMusicDockColour): On (default) | Off (built, task 130, 2026-12-20). Only while the Music tab is shown, the dock gets a soft wash of the two cover colours (up to 55 percent on black, 28 percent over the glass) and a faint glow in the main colour; it fades back on every other tab. music.ts writes --dock-tint / --dock-tint-a / --dock-tint-b on #dock, tabs.css draws and fades them (@property).
- Island > Island screen (islandScreen): Main screen (default) | Screen 1-4 (built, task 125, 2026-12-20). main.rs set_island_screen moves the full-screen window onto that screen (Windows' order; a missing screen = main). Also: touch-hide / Desktop only / full screen now look only at the island's own screen: an app on another screen counts as "desktop".
- Island > Dock slide effects (dockSlide): On (default) | Off (built, task 133). Off = the lighter pill and the grid-button unfold jump instead of sliding (data-dock-slide, tabs.css).
- Music > Music tab: dock glow (tabMusicDockGlow): On (default) | Off (built, task 133). The faint coloured glow under the dock (black theme), apart from the colour wash switch (data-dock-glow, tabs.css).
- Engine (task 103, built in steps E1...): Engine > Provider (engineProvider: OpenRouter | Groq | Gemini | OpenAI | Claude), one model text per provider (engineModel_<provider>), one API key per provider (engineKey_<provider>, control "key": password box + Save / Remove; the key is locked by Rust with Windows DPAPI in %APPDATA%\Islet\engine-keys.json, never in the settings, never in backup.json, never read back by the page). E1 built 2026-12-20.
- Engine > Test connection (engineTest, control "test"; built, task 103 E2): one tiny question to the chosen provider + model; shows "Works: <answer>" or the error. Holds no value.
- Engine > Subtitles (subtitlesMode On default | Off; subtitlesSeconds 3; subtitlesSize 22 px; subtitlesBottom 64 px; built, task 103 E4a): the words the engine says show at the bottom of the screen like a film's subtitles, then fade out. Code: src/subtitles.ts + subtitles.css, console test notch.subtitle("text").
- Engine > Translation (translateSeconds 20, 0 = until closed; translateShowOriginal On default | Off; translateSize 18 px; built, task 141): the island card that shows a translation asked for by voice (direction, translation big, original small, Copy, Close; Arabic reads right to left). Code: src/engineTools/translate.ts + translate.css. Interpreter mode (task 141 step 3, tool translate_mode): translateModeA English / translateModeB Arabic (the pair when you only say "translation mode"), translateModeKeepCard On default (card stays until "stop translating").
- Engine > Brain > Selected text by voice (engineSelectedText On default | Off; built, task 141): may the model read the text selected in another app (tool selected_text). Off = the tool is not offered.
- Engine > Dictation (task 142): dictationKey Left Alt default | F9 | Off; dictationPolish On default | Off (AI tidy-up). Hold to talk, double tap = hands-free, Esc cancels. Switches: dictationCorrections, dictationLists, dictationHandsFree, dictationEsc, dictationStatus, dictationLive (Off default), dictationKeepClipboard, dictationIfMoved (copy | paste), dictationHistory, dictationHistoryDays 30, dictationStats (dictationLog.ts). Engine > Translation: translateEnabled, interpreterEnabled. Code: dictation.rs (key, clean-up, writing), dictate.ts (microphone).
- Engine > Voice (task 103 E4b, built 2026-12-20): Push to talk (voiceMode: Hold Right Ctrl default | Off), Speech to text (voiceService: Groq default | OpenAI; uses that provider's key), Show what I said (voiceShowHeard: On default | Off). Code: ptt.rs (watches Right Ctrl), voice.ts (records the mic while held), enginestt.rs (Whisper upload). Listening and Thinking show (voiceStatusPlace: On the island default | As subtitles): the glowing status while you talk or dictate; an open island uses subtitles. Code: src/popups/voiceStatus.ts + .css.
- Engine > Island output (task 139 P1, built 2026-12-20): Done chip (engineChipMode: On default | Off), Done chip stays for (engineChipSeconds 2 s). The small icon + word chip on the island when the engine did something with the island. Code: src/popups/engineChip.ts + .css, src/engineActions.ts (the page side of the bridge enginepage.rs), console test notch.engineAction(name, args).
- Engine > Memory (memoryEnabled On default | Off; memoryChip On default | Off; memoryMax 50 | 100 default | 200; memoryList = the list with add, edit, pin, delete, forget everything; built, task 143): what Islet remembers about you, said by voice or typed. Code: src/memory.ts, src/engineTools/memory.ts.
- Engine > Listen and summarize (listenEnabled On default | Off; listenSeconds 30 | 60 default | 180 | 300; built, task 144): summarizes what the PC is playing on a card (Summarize now, Cancel, Copy, Close). Code: listen.rs, src/engineTools/listen.ts + .css.
- Engine > PC stats and speed (statsEnabled On default | Off; speedTestEnabled On default | Off; statsSeconds 20; built, task 145): processor, memory, disk C and uptime, or ping / download / upload, on a card. Code: pcstats.rs, src/engineTools/stats.ts.

- Game mode > Hide in games (Off default).
- WhatsApp > WhatsApp (whatsappEnabled: On | Off default) and Link with your phone (whatsappLink: state, QR code, Log out; built). Unofficial link like WhatsApp Web. Code: whatsapp.rs, src/whatsappPanel.ts, whatsapp-bridge/bridge.js.
- WhatsApp > Messages (whatsappNotify On default | Off; whatsappShowText On default | Off; whatsappSeconds 6): a new message on the island, click = reply bar with emoji. Code: src/popups/whatsapp.ts + .css.
- WhatsApp reply bar, + button: choose a file, the typed words become its caption (no setting). Code: src/popups/whatsappAttach.ts.
- WhatsApp reply bar, microphone: record a voice message (up to 5 minutes), bin or send (no setting). Code: src/popups/whatsappVoice.ts + oggOpus.ts.
- WhatsApp > Messages > Photos and videos (whatsappPhoto On default | Off): an eye button on the message opens a panel under the island with bigger / close buttons. Code: src/popups/whatsappPhoto.ts, main.rs set_panel_rect.
- Engine > Island output > Done sound (doneSound On default | Off; doneSoundVolume 50): two soft notes when a voice action succeeds; questions stay silent. Code: src/doneSound.ts.
- Engine > Island output > Views for answers (voiceViews On default | Off) and View stays for (voiceViewSeconds 12): PC, disk, weather, battery, to-do / event lists and sums on the island. Code: src/engineTools/views.ts + .css.
- Engine > Island output > Prayer times country (prayerMethod Automatic default | a country from the list | Other = World League): voice view with a countdown. Code: src/engineTools/prayer.ts.
- Engine > Island output > Network graphs stay for (netViewSeconds 30): live download / upload graphs by voice. Code: src/engineTools/network.ts, views.ts, src-tauri/src/netstats.rs.
- Engine > Island output > Top apps shown (topAppsCount 4): CPU and GPU top apps by voice. Code: src/engineTools/topapps.ts, views.ts, src-tauri/src/topapps.rs.
- Each island view is its own card with a shared header (day ring, date, time); it stays while the cursor is on it. Prayer has five sky-coloured capsules; the next one fills with water and glows. Code: src/engineTools/views.ts + .css.

- Home widgets (Edit on Home to add): Prayer, Network, Top apps (src/home/islandwidgets.ts + .css); PC, Speed, Listen, Memory have the glow look (aiwidgets.css). They follow the prayer city / method settings.

- Pop-ups > Alerts: prayer (first reminder 15 min before adhan, second 5 min before, at adhan; 0 / Off disables each), calendar events (minutes before), rain, PC memory / disk, battery full, time on screen.
- Wallpaper video fit (wallpaperDefaultFit: Original default | Fill | Stretch); the Wallpaper tab also has these three buttons for the playing video, remembered per video. Code: src/tabs/wallpaper.ts, wallpaper.html.
- Startup animation (Island): On / Off, the island writes 'islet' by hand when the app starts.
- Wallpaper has its own page: folders, look, sound, and when it pauses (now also: full screen On by default, focused app Off by default).
- Settings window: grouped pages with icons, search, a live island preview, picture tiles for Look and Theme.
- Settings previews run your real island: scene buttons per page, and the island reacts to your mouse.
- Desktop widgets (page Desktop widgets): Clock (deskClock On), Clock style (deskClockStyle Classic | Digital), Music (deskMusic On), System (deskSystem On). Liquid glass ones: Time (deskTime On), Tall hour (deskStack Off), Calendar (deskCalendar On), Date, Week, Round clock (deskDate / deskWeek / deskOrb Off). Also Weather, Battery, To-do, Sticky note, Progress, Focus timer (Off). Add / remove: gallery (tray > Desktop widgets, or the + on a widget) and the X on a widget. Code: src/desktop/, src-tauri/src/deskwidgets.rs.
- Home widgets (Edit on Home to add): Next up, Disk, Today (src/home/morewidgets.ts + .css). No settings.

- Desktop widgets > Smooth live glass (deskGlassVideo): On (default) | Off; also in the widget menu. Island > Glass over a live wallpaper (islandGlassVideo): Pictures (default) | Video (Glass and Frost, only while the desktop shows).
- Desktop widgets > Wave visibility (waveVisibility): Desktop only (default) | Always shown; also in the widget menu. The wave moves only for music players, never browser sound alone.

- Desktop widgets: a look for each widget (Black / Glass / Frost tabs in the widget gallery; Day and Visualizer have one default look). New Prayer widget (uses Weather: city and Prayer times country).
- Desktop widgets: Prayer reminder glow (On default): the coming prayer glows in its last 10 minutes.
- Tray > Widget layouts: Chill, Focus, My layout; load one or save the desktop into it.
- Desktop widgets: Snap widgets into line (On default): edit mode lines widgets up with each other and the screen middle.
- Islet taskbar (Off default) and Taskbar look: Glass / Transparent / Frost.
- Desktop widgets page: Windows taskbar look (Off / Glass / Frost).
- Desktop widgets > Windows taskbar water edge (On default): the taskbar pieces swell toward the cursor (Glass / Frost).
