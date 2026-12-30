<div align="center">

# Islet

**A Dynamic-Island-style notch for your Windows desktop.**
It sits at the top of your screen, shows what is happening on your PC, and opens into a small control center.

Built with Tauri 2, TypeScript and Rust. Windows only.

<img src="docs/screenshots/pill-music.png" alt="Islet closed, showing the song that is playing" width="760">

</div>

---

## What it looks like

### Pills

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/pill-closed.png" alt="the closed island"></td>
    <td width="50%"><img src="docs/screenshots/pill-music.png" alt="cover and synced lyrics"></td>
  </tr>
  <tr>
    <td align="center"><b>Idle</b>: the closed island</td>
    <td align="center"><b>Music</b>: cover and synced lyrics</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/pill-timer.png" alt="counting down, with stop"></td>
    <td width="50%"><img src="docs/screenshots/pill-record.png" alt="time and stop button"></td>
  </tr>
  <tr>
    <td align="center"><b>Timer</b>: counting down, with stop</td>
    <td align="center"><b>Recording</b>: time and stop button</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/pill-shazam.png" alt="the song it found"></td>
    <td width="50%"><img src="docs/screenshots/pill-bluetooth.png" alt="a device connecting"></td>
  </tr>
  <tr>
    <td align="center"><b>Shazam</b>: the song it found</td>
    <td align="center"><b>Bluetooth</b>: a device connecting</td>
  </tr>
</table>

### Tabs

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/music.png" alt="cover, time line and controls"></td>
    <td width="50%"><img src="docs/screenshots/timer.png" alt="timer, pomodoro and stopwatch"></td>
  </tr>
  <tr>
    <td align="center"><b>Music</b>: cover, time line and controls</td>
    <td align="center"><b>Timer</b>: timer, pomodoro and stopwatch</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/wallpaper.png" alt="live videos and pictures"></td>
    <td width="50%"><img src="docs/screenshots/controls.png" alt="brightness, volume and switches"></td>
  </tr>
  <tr>
    <td align="center"><b>Wallpaper</b>: live videos and pictures</td>
    <td align="center"><b>Controls</b>: brightness, volume and switches</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/todo.png" alt="your list and reminders"></td>
  </tr>
  <tr>
    <td align="center"><b>To-do</b>: your list and reminders</td>
  </tr>
</table>

### Web search

<table>
  <tr>
    <td width="33%"><img src="docs/screenshots/search-web.png" alt="top results"></td>
    <td width="33%"><img src="docs/screenshots/search-youtube.png" alt="pick a video"></td>
    <td width="33%"><img src="docs/screenshots/search-movies.png" alt="and where to watch"></td>
  </tr>
  <tr>
    <td align="center"><b>Web</b>: top results</td>
    <td align="center"><b>YouTube</b>: pick a video</td>
    <td align="center"><b>Movies</b>: and where to watch</td>
  </tr>
</table>

### Themes

<table>
  <tr>
    <td width="33%"><img src="docs/screenshots/theme-black.png" alt="solid notch"></td>
    <td width="33%"><img src="docs/screenshots/theme-glass.png" alt="your desktop through it"></td>
    <td width="33%"><img src="docs/screenshots/theme-frost.png" alt="blurred glass"></td>
  </tr>
  <tr>
    <td align="center"><b>Black</b>: solid notch</td>
    <td align="center"><b>Glass</b>: your desktop through it</td>
    <td align="center"><b>Frost</b>: blurred glass</td>
  </tr>
</table>

## Features

### The island
- Two looks: **attached** (a notch with flared shoulders, flat on top) or a **floating pill**.
- Smooth open and close motion, with an optional "water" edge that swells toward your cursor.
- Idle pill you can arrange: clock, date, battery and weather, each on the left, middle, right or off. It can also shrink to a mini look or hide completely.
- Three themes: **Black**, **Glass** (your desktop bent like a lens behind the island) and **Frost** (blurred glass).
- Hides when you touch it inside an app, in full screen, or when you only want it on the desktop. Hold the cursor on the top edge to bring it back.
- Pick which screen the island lives on.

### Live activities
Pop-ups and pills appear when something happens, and they stack as side pills when several are active:
- Volume, brightness, Bluetooth, Caps Lock, Wi-Fi and charger events
- Notifications and downloads
- Copied chip, to-do reminders and the timer
- **Game mode**: live CPU, RAM, GPU and FPS while a game is in front
- Discord voice pill with mute, deafen and leave buttons
- Shazam, to name the song that is playing

### Music
- A music pill with album art, a wave, and the song name, placed where you like.
- Synced lyrics from several sources, shown line by line or word by word.
- A Music tab with cover-colored backgrounds, a sound spectrum and a look per theme.
- When Windows gives no album cover, Islet looks it up in Apple's public music search by song and artist.

### Tabs and dock
- **Home** (movable widgets, including a clock and a calendar), **Music**, **Timer**, **Clipboard**, **Record** (OBS), **To-do**, **Controls** and **Wallpaper**.
- A dock under the island that drops out like a drop of water. It shows Home, Clipboard and a grid button that unfolds the rest.
- Home widgets work like an edit mode: dashed tiles, drag, resize from the edges, and a shelf to add more.

### Shortcuts and docks on the screen edges
- Small **shortcut pills** next to the closed island.
- **Edge docks**: one on the left for your apps, one on the right for island functions. Drop a file on the right one to save it as a Clipboard card.

### Clipboard
Drop files on the Clipboard tab to keep them as cards, sort them into folders, and drag a card back out to the desktop, a folder or another app.

### Desktop widgets and Windows looks
- Glass widgets on the desktop: music, sound wave, day and prayer times.
- Optional Glass, Frost or Clear looks for the real Windows taskbar, Start menu and search.

### WhatsApp (optional)
Link it with a QR code to see messages on the island and reply with text, files or voice.

### Live wallpaper
Play a video or picture behind your desktop icons. It pauses on battery, during games and on the lock screen, and the lock screen can show the same picture.

### Talk to it (optional)
Hold **Right Ctrl**, speak, and let go. Islet turns your voice into text, asks the AI service you chose, and answers as a subtitle at the bottom of the screen.
- Bring your own key for **Groq, Gemini, OpenRouter, OpenAI** and others. The key is stored encrypted with Windows (DPAPI).
- Simple commands like "pause", "next" or "volume 40" run instantly without any AI.
- Many built-in tools: timer, reminder, to-do, calendar, clipboard, recording, wallpaper, island settings, per-app volume, window snapping, weather, quick math, Wi-Fi, Bluetooth and more.
- Say "undo that" to reverse the last change.
- It only listens while the key is held down.

## Getting started

You need Windows 10 or 11, [Node.js](https://nodejs.org), [Rust](https://rustup.rs) and the Microsoft Edge WebView2 runtime (already included in current Windows).

```bash
git clone https://github.com/lyrrme-gif/Islet.git
cd Islet
npm install
npm run tauri dev
```

Or just double-click `Start_Islet.bat`. It installs the tools on the first run and then starts the island.

Right-click the tray icon to open **Settings**. Optional pieces:
- **Voice and AI**: Settings > Engine, paste a key and press Test connection.
- **Recording tab**: needs [OBS Studio](https://obsproject.com) with its WebSocket server on.
- **Discord pill**: sign in from Settings > Discord and press Authorize.

Your settings and data stay on your computer. A backup file is written automatically, so a settings reset does not lose your layout.

## Tech

| Part | What it uses |
|---|---|
| Window and system access | Tauri 2 and Rust (media, Bluetooth, Wi-Fi, audio, clipboard, game stats, screen capture) |
| Page | Vite, TypeScript and CSS, with no UI framework |
| Glass and Frost | DXGI screen capture and a WebGL shader |
| Voice | Push to talk, Whisper speech to text, streamed answers |

## Project layout

```
src/                 the page: island, tabs, widgets, settings, themes (TypeScript + CSS)
src/tabs/            one file per tab
src/engineTools/     the tools the voice assistant can use
src-tauri/src/       Rust: everything that talks to Windows
docs/screenshots/    the pictures in this README
SETTINGS.md          the running list of every setting
```

## Status

Islet started as a learning project and grows one small step at a time. It runs from source (`npm run tauri dev`); there is no installer yet. The screenshots are rendered from the island's preview mode, with sample data.
