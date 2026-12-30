// previewBoot.ts: the REAL island running inside the settings window (index.html?preview). It is a copy that can change nothing: no Rust calls, nothing saved.

const callbacks: ((event: unknown) => void)[] = []; // the page's event listeners
const heard = new Map<string, number[]>(); // event name -> listeners
const emit = (name: string, payload: unknown) => heard.get(name)?.forEach((id) => callbacks[id]({ event: name, id, payload })); // play the part of Rust

export async function startPreview(): Promise<void> {
  document.documentElement.style.colorScheme = "dark"; // the same as the settings window: with a different one the browser paints white behind this frame
  const RealSocket = window.WebSocket; // the normal live connection
  window.WebSocket = new Proxy(RealSocket, { // the preview must not talk to your OBS
    construct(Socket, [url, protocol]: [string, string?]) { // somebody opens a connection
      if (protocol !== "obswebsocket.json") return new Socket(url, protocol); // not OBS (the dev server's reload line): as usual
      return { readyState: 0, send() {}, close() {} }; // OBS: a line that never connects, so no real recording shows
    },
  });
  let waiting = 0; // the scene that is about to start (so changing page can cancel it)
  let current = "island"; // the settings page being previewed
  const forced = (): Record<string, string | number> => ({ // what the preview changes in your settings (only in this frame, never saved)
    voiceStatusPlace: "island", // the voice states show on the pill, never as subtitles
    islandVisibility: "always", islandFullscreenHide: "off", idleLook: "mini", idleSeconds: 3600, // the preview never hides
    shortcutsMode: current === "shortcuts" ? "always" : "off", // shortcut pills only on their own page
    ...(current === "edge" ? {} : { edgeLeft: "off", edgeRight: "off" }), // edge docks only on their own page
    whatsappEnabled: "on", whatsappNotify: "on", // the sample messages must show even when yours are off
    timerPillEnabled: "on", recordPillEnabled: "on", shazamPillEnabled: "on", copiedPillEnabled: "on", // the same for the sample pills
  });
  const read = Storage.prototype.getItem; // the real way to read storage
  Storage.prototype.getItem = function (key: string) { // every read in this frame goes through here
    const text = read.call(this, key); // what is really saved
    if (key === "islet-home-layout") return "[]"; // no widgets in the preview: Home shows only the islet name (user wants it so; your saved layout is not touched)
    if (key === "islet-home-apps") return "[]"; // no pinned apps in the preview either, so the name really is alone (your pins are not touched)
    if (key === "islet.unpinnedTabs") return JSON.stringify(["music", "timer", "clipboard", "record", "todo", "calendar", "controls", "wallpaper"]); // only the Home icon at the top left (the tab being shown still gets its own)
    return key === "islet-settings" ? JSON.stringify({ ...JSON.parse(text || "{}"), ...forced() }) : text; // settings get the preview's changes on top
  };

  const wall = document.createElement("canvas"); // the pretend desktop picture: shown behind the island AND handed to the glass
  const photo = new Image(); // the Windows 11 dark wallpaper, read from this PC's own Windows folder
  photo.crossOrigin = "anonymous"; // without this the glass may not read the picture's dots
  photo.src = "http://asset.localhost/" + encodeURIComponent("C:\\Windows\\Web\\Wallpaper\\Windows\\img19.jpg"); // Tauri's address for a file on disk
  await photo.decode().catch(() => {}); // wait for it; a PC without that file keeps the drawn colours
  const paint = () => { // draw it at the screen's real sharpness
    wall.width = Math.round(innerWidth * devicePixelRatio); // width in real dots
    wall.height = Math.round(innerHeight * devicePixelRatio); // height in real dots
    const g = wall.getContext("2d")!; // the pen
    g.fillStyle = "#101a38"; // dark blue base
    g.fillRect(0, 0, wall.width, wall.height); // fill everything
    for (const [x, y, r, colour] of [[0.15, 1.1, 0.6, "#2f8cff"], [0.9, 0, 0.5, "#8a6cff"], [0.42, 0.02, 0.14, "#ff7ab6"], [0.55, 0.1, 0.12, "#ffc46b"], [0.62, 0, 0.13, "#4fe0c0"]] as const) { // soft colour spots, some right behind the island so glass has something to show
      const spot = g.createRadialGradient(x * wall.width, y * wall.height, 0, x * wall.width, y * wall.height, r * wall.width); // fades from the middle outwards
      spot.addColorStop(0, colour); // full colour in the middle
      spot.addColorStop(1, "transparent"); // nothing at the rim
      g.fillStyle = spot; // paint with it
      g.fillRect(0, 0, wall.width, wall.height); // over the whole picture
    }
    if (photo.naturalWidth) { // the real wallpaper loaded: put it over the drawn colours
      const grow = Math.max(wall.width / photo.naturalWidth, wall.height / photo.naturalHeight); // big enough to cover everything
      const w = photo.naturalWidth * grow, h = photo.naturalHeight * grow; // its size on the preview
      g.drawImage(photo, (wall.width - w) / 2, (wall.height - h) / 2, w, h); // centred, like Windows "Fill"
    }
    const url = wall.toDataURL(); // the picture as an address
    const next = new Image(); // read it before showing it, so a redraw never leaves an empty frame
    next.src = url; // start reading
    void next.decode().then(() => (document.documentElement.style.background = `#101a38 url(${url}) 0 0 / 100% 100%`)); // the same picture as the page's background
  };
  let region = { x: 0, y: 0, w: 0, h: 0 }; // the piece of the desktop the glass asked for
  const realFetch = window.fetch.bind(window); // the normal fetch
  window.fetch = async (input, init) => { // the glass asks a made-up address for its picture
    if (input !== "http://glass.localhost/capture") return realFetch(input, init); // everything else is untouched
    if (!region.w || !region.h) return new Response(null, { status: 204 }); // nothing asked for yet
    const pixels = wall.getContext("2d")!.getImageData(region.x, region.y, region.w, region.h).data; // cut that piece out
    for (let i = 0; i < pixels.length; i += 4) [pixels[i], pixels[i + 2]] = [pixels[i + 2], pixels[i]]; // swap red and blue, the order the real capture uses
    return new Response(new Uint8Array(pixels.buffer), { headers: { "X-Width": String(region.w), "X-Height": String(region.h) } }); // send it with its size
  };
  const pc = { cpu: 23, ramUsed: 9.4, ramTotal: 16, uptimeMin: 194, drives: [{ name: "C:", used: 180, total: 256 }, { name: "D:", used: 410, total: 1000 }], battery: { percent: 76, plugged: false, minutes: 205 } }; // made-up PC numbers for the answer cards
  const apps = { cpu: [{ name: "Browser", percent: 18 }, { name: "Spotify", percent: 6 }, { name: "Discord", percent: 3 }], gpu: [{ name: "Browser", percent: 12 }, { name: "Desktop", percent: 4 }] }; // made-up busiest apps
  let got = 0, sent = 0; // made-up network byte counters, they only grow
  const sampleIcon = "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 24 24"><circle cx="12" cy="12" r="11.500" fill="#8a6cff"/><path d="M10 16V7l7-1.500v9" fill="none" stroke="#fff" stroke-width="1.800" stroke-linecap="round" stroke-linejoin="round"/><circle cx="8.500" cy="16" r="2" fill="#fff"/><circle cx="15.500" cy="14.500" r="2" fill="#fff"/></svg>'); // a made-up app icon (a purple dot with notes)
  const sampleCover = "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120"><defs><linearGradient id="g" x2="1" y2="1"><stop stop-color="#ff7ab6"/><stop offset="1" stop-color="#3b4cca"/></linearGradient></defs><rect width="120" height="120" fill="url(#g)"/><circle cx="84" cy="38" r="18" fill="#ffd9a0"/></svg>'); // a made-up album cover
  const cover = (key: string) => emit("media-art", { app: "test", key, data: sampleCovers[["test", "test1", "test2"].indexOf(key)] }); // send one pretend cover
  const sampleCovers = [sampleCover, sampleCover.replace("ff7ab6", "4fe0c0").replace("3b4cca", "14532d"), sampleCover.replace("ff7ab6", "ffc46b").replace("3b4cca", "9f1239")]; // each pretend song has its own colours
  const siteIcon = (domain: string) => `https://www.google.com/s2/favicons?domain=${domain}&sz=64`; // the same icon address the real search uses
  const searchCovers = [...sampleCovers, sampleCover.replace("ff7ab6", "79b0ff").replace("3b4cca", "2f2f7f")]; // the three song covers and a blue one, for four results
  const hit = (title: string, line: string, image = "") => ({ title, line, image, url: "" }); // one made-up search result
  const found: Record<string, (ReturnType<typeof hit> & Record<string, unknown>)[]> = { // the made-up results of each kind of search
    youtube: [hit("How glass is made", "Sample channel · 8:12", searchCovers[0]), hit("A walk by the sea", "Sample channel · 24:05", searchCovers[1]), hit("Easy pasta at home", "Sample channel · 6:40", searchCovers[2]), hit("Rain on the window", "Sample channel · 15:30", searchCovers[3])],
    web: [{ ...hit("Casablanca travel guide", "wikipedia.org", siteIcon("wikipedia.org")), snippet: "Where to go, what to see and how to get around the city, neighbourhood by neighbourhood." }, hit("Weather and seasons", "wikipedia.org", siteIcon("wikipedia.org")), hit("Old town walking map", "wikipedia.org", siteIcon("wikipedia.org")), hit("Food and markets", "wikipedia.org", siteIcon("wikipedia.org"))],
    movies: [["The Sample Voyage", "Movie · 2024 · ★ 7.8"], ["Night of Examples", "Movie · 2023 · ★ 7.1"], ["Made Up Summer", "Series · 2025 · ★ 6.9"], ["Paper Harbour", "Series · 2022 · ★ 7.4"]].map(([title, line], i) => ({ ...hit(title, line, searchCovers[i]), snippet: "A made-up story for the preview: two friends follow an old map across the sea and find much more than they ever planned to.", found: true, services: [{ name: "Netflix", logo: siteIcon("netflix.com"), url: "" }, { name: "Crunchyroll", logo: siteIcon("crunchyroll.com"), url: "" }, { name: "Amazon Prime Video", logo: "", url: "" }] })),
  };
  const words = ["This is a sample line", "The preview sings along", "Each line lights in turn", "Drag the time line to move", "Made-up words for testing"]; // made-up lyrics (not from any real song)
  const sampleLines = Array.from({ length: 50 }, (_, i) => ({ t: i * 4000, text: words[i % words.length] })); // one line every 4 seconds
  let control: (action: string, positionMs?: number) => string = () => ""; // the pretend player, filled in once the island has started
  const playSample = (status?: string) => { n.music(status); cover("test"); }; // the pretend song with its pretend cover
  // Made-up wallpapers for the Wallpaper tab: a sky, a sun and two hills, each in its own colours (drawn here, no real files).
  const scenery = (sky: string, low: string, hill: string, near: string) => "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#${sky}"/><stop offset="1" stop-color="#${low}"/></linearGradient></defs><rect width="320" height="180" fill="url(#s)"/><circle cx="230" cy="62" r="24" fill="#ffe2a8"/><path d="M0 128Q70 78 150 122T320 108V180H0Z" fill="#${hill}"/><path d="M0 160Q100 118 190 152T320 144V180H0Z" fill="#${near}"/></svg>`);
  const walls = [["Evening hills", scenery("3b4cca", "ff7ab6", "4a2f7a", "241a4a")], ["Green valley", scenery("2f8cff", "a8f0d8", "1f7a55", "14532d")], ["Warm desert", scenery("9f1239", "ffc46b", "b45f2c", "6b2a1a")], ["Night sea", scenery("0b1030", "2f5fbf", "173a6e", "0c1f40")], ["Soft morning", scenery("8a6cff", "ffd9a0", "7a5a9a", "3f2f66")], ["Ice field", scenery("1d6f8f", "d8f4ff", "7fb8d0", "3a6f8a")]];

  const stub = { // stands in for Rust: remembers who listens and hands out made-up numbers
    transformCallback: (run: (event: unknown) => void) => callbacks.push(run) - 1,
    invoke: async (command: string, args?: { event?: string; handler?: number; x?: number; y?: number; w?: number; h?: number }) => {
      if (command === "plugin:event|listen") heard.set(args!.event!, [...(heard.get(args!.event!) ?? []), args!.handler!]);
      if (command === "glass_set_region") { // the glass chose its piece of the desktop
        region = { x: args!.x!, y: args!.y!, w: args!.w!, h: args!.h! }; // remember it
        setTimeout(() => emit("glass:frame", null), 60); // and say a picture is ready
      }
      if (command === "media_control") { const a = args as unknown as { action: string; positionMs: number }; cover(control(a.action, a.positionMs)); } // the player buttons
      if (command === "lyrics_get") setTimeout(() => emit("lyrics", { key: (args as unknown as { key: string }).key, lines: sampleLines, error: false }), 80); // the made-up lyrics arrive a moment later
      if (command === "search_cards") return found[(args as unknown as { kind: string }).kind] ?? found.web; // made-up search results
      if (command === "controls_get") return { brightness: 70, volume: 45, muted: false, wifi: true, bluetooth: true, night_light: false, focus: false, power_mode: 1, plugged: false, charging: false, battery: 76 }; // made-up switches for the Controls tab
      if (command === "wallpaper_list") { const video = (args as unknown as { kind: string }).kind === "video"; return walls.map(([name], i) => ({ name: name + (video ? ".mp4" : ".jpg"), path: "sample:" + i, size: i + 1 })); } // the made-up files of the Wallpaper tab
      if (command === "wallpaper_thumb") return walls[Number((args as unknown as { path: string }).path.split(":")[1])]?.[1] ?? null; // and their small pictures
      if (command === "screen_list") return ["Screen 1"]; // one pretend screen for the Wallpaper tab
      if (command === "media_app_icon") return sampleIcon; // the pretend song has no real app: show a sample icon
      if (command === "pc_numbers") return pc; // the PC card asks every second
      if (command === "top_apps") return apps; // the top apps card too
      if (command === "net_bytes") return [(got += 900000 + Math.random() * 2500000), (sent += 100000 + Math.random() * 500000)]; // the network card too
      return null;
    },
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
  };
  Object.assign(window, { isletStub: stub }); // Tauri locks its own name inside the app, so vite.config.ts makes the Tauri code look here first
  Storage.prototype.setItem = Storage.prototype.removeItem = Storage.prototype.clear = () => {}; // this frame never saves (the settings window still does)
  paint(); // the desktop picture must exist before the island starts
  addEventListener("resize", paint); // and follows the frame's size
  await import("./main"); // the real island
  const { endAllActivities } = await import("./activities"); // to clear pop-ups
  const { openIsland, closeForDrop } = await import("./notch"); // open / close
  const { setTab } = await import("./tabs/tabs"); // choose a tab
  const { state } = await import("./state"); // is the island open?
  const views = await import("./engineTools/views"); // the answer cards
  const { previewSummary } = await import("./engineTools/listen"); // the summary card
  const { showVoiceStatus, hideVoiceStatus, showVoiceWords } = await import("./popups/voiceStatus"); // Listening, Thinking ...
  const { getSetting, setSetting } = await import("./settingsStore"); // to pretend a folder is chosen
  const timer = await import("./tabs/timerStore"); // to start and stop a sample timer
  const { testRecordPill } = await import("./popups/record"); // the sample recording pill
  const { box: whatsappBox } = await import("./popups/whatsapp"); // a click on it opens the reply bar
  const n = (window as unknown as { notch: Record<string, (...a: unknown[]) => void> }).notch; // the console tests

  const style = document.createElement("style"); // one extra rule for this frame
  style.textContent = "html,body{overflow:hidden!important}" // no scrollbars in the preview
    + "html[data-page=edge] body *{visibility:hidden!important}html[data-page=edge] .ed-dock,html[data-page=edge] .ed-dock *{visibility:visible!important}" // the Edge docks page shows the docks alone
    + "html[data-page=edge] .ed-dock:not(.away){transform:none!important;transition:none!important}"; // and keeps them slid out
  style.textContent += ".home-bar{display:none!important}"; // the empty Home in the preview shows the name only, no Edit button
  document.head.append(style); // switch it on

  const tab = (id: string) => () => { openIsland(); setTab(id); }; // the open island on one tab
  const rest = () => {}; // just the closed island
  const sun = '<svg viewBox="0 0 24 24" fill="none" stroke="#ffd15c" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2"/></svg>'; // a little sun for the weather card
  const weather = () => views.showWeather({ city: "your city", temp: "21°", condition: "Sunny", icon: sun, range: "14° to 23°", hours: ["14:00", "15:00", "16:00", "17:00", "18:00"].map((label, i) => ({ label, icon: sun, temp: [21, 23, 22, 19, 17][i] + "°" })) }); // made-up weather
  const prayer = () => { // made-up prayer times, the next one two hours from now
    const times = [["Fajr", "06:55"], ["Dhuhr", "13:28"], ["Asr", "16:05"], ["Maghrib", "18:31"], ["Isha", "19:58"]].map(([name, text]) => ({ name, text })); // the five
    views.showPrayer("your city", times, { ...times[2], at: Date.now() + 2 * 3600000 }); // show them
  };
  const network = () => { for (let i = 0; i < 30; i++) views.showNetwork(2000000 + Math.sin(i / 3) * 1200000, 400000 + Math.cos(i / 4) * 250000); }; // fill both lines at once
  const translation = () => n.engineAction("translate", { text: "Where is the train station?", translation: "Où est la gare ?", from: "English", to: "French" }); // the real translation card
  const timerPill = () => { timer.setMode("timer"); timer.pressReset(); timer.pressGo(); }; // a sample timer that runs
  const shazam = () => emit("shazam-result", { ok: true, title: "Sample Song", artist: "Sample Artist", cover: sampleCover, spotify: "sample" }); // a sample song found
  const message = (kind: string, text: string) => () => emit("whatsapp-message", { chat: "sample", id: String(Date.now()), name: "Sara", from: "Sara", kind, text, file: "", ts: Date.now() / 1000 }); // a sample WhatsApp message
  const search = (kind: string, query: string) => () => void n.engineAction("search_cards", { kind, query }); // the real search result card
  const musicTab = () => { playSample(); tab("music")(); }; // the Music tab with the sample song
  let voiceTimers: number[] = []; // the made-up talking that is still waiting
  const voiceScene = (kind: "listening" | "thinking" | "dictating" | "handsfree" | "writing") => { // one voice state, with made-up words
    voiceTimers.forEach(clearTimeout);
    voiceTimers = [];
    hideVoiceStatus();
    const later = (ms: number, run: () => void) => voiceTimers.push(window.setTimeout(run, ms));
    showVoiceStatus(kind);
    if (kind !== "listening") return;
    later(900, () => showVoiceWords("set a timer"));
    later(1900, () => showVoiceWords("set a timer for ten"));
    later(2900, () => showVoiceWords("set a timer for ten minutes and remind me"));
    later(4000, () => { showVoiceStatus("thinking"); showVoiceWords("Set a timer for 10 minutes and remind me.", true); });
  };
  const scenes: Record<string, [string, () => void][]> = {
    whatsapp: [["Message", message("text", "See you at 6?")], ["Photo", message("image", "Look at this")], ["Voice message", message("audio", "")], ["Reply", () => { message("text", "See you at 6?")(); whatsappBox.click(); }]],
    engine: [["Google search", search("web", "Casablanca")], ["YouTube", search("youtube", "relaxing videos")], ["Movies and series", search("movies", "adventure films")]],
    translate: [["Translation", translation]],
    cards: [["PC", () => views.showPc(pc)], ["Weather", weather], ["Prayer", prayer], ["Network", network], ["Top apps", () => views.showTopApps(apps)], ["Summary", previewSummary]],
    island: [["Closed", rest]], // Appearance page: just the island
    edge: [["Your docks", rest]], // the two real docks
    idle: [["Your closed pill", rest]],
    popups: [["Volume", () => n.volume(0.6, false)], ["Brightness", () => n.brightness(0.8)], ["Bluetooth", () => n.bluetooth("WH-1000XM5", true)], ["Charging", () => n.power("charging", 0.54)], ["Wi-Fi", () => n.wifi("Home", true)], ["Caps Lock", () => n.lockkey(true)], ["Prayer", () => n.alert("prayer")], ["Message", () => n.notification("WhatsApp", "Sara", "See you at 6?")], ["Download", () => n.download("video.mp4")], ["Copied", () => n.copied("text")]],
    music: [["Playing", () => playSample()], ["Paused", () => playSample("paused")], ["Music tab", musicTab]],
    gamemode: [["In a game", () => n.gamemode()]],
    discord: [["Voice call", () => n.discord(4)]],
    tabs: [["Home", tab("home")], ["Music", musicTab], ["Timer", tab("timer")], ["Clipboard", tab("clipboard")], ["To-do", tab("todo")], ["Calendar", tab("calendar")], ["Record", tab("record")], ["Controls", tab("controls")], ["Wallpaper", () => { if (!getSetting("wallpaperFolder")) setSetting("wallpaperFolder", "Wallpapers"); tab("wallpaper")(); }], ["Music pill", () => playSample()], ["Timer pill", timerPill], ["Recording pill", () => testRecordPill("run")], ["Shazam pill", shazam]],
    home: [["Home", tab("home")]],
    clipboard: [["Clipboard tab", tab("clipboard")]],
    timer: [["Timer tab", tab("timer")], ["Timer pill", timerPill]],
    record: [["Record tab", tab("record")], ["Recording pill", () => testRecordPill("run")], ["Saved", () => testRecordPill("saved")]],
    voice: (["listening", "thinking", "dictating", "handsfree", "writing"] as const).map((kind) => [kind === "handsfree" ? "Hands-free" : kind[0].toUpperCase() + kind.slice(1), () => voiceScene(kind)]), // the voice states, always on the pill
  };
  const list = (page: string) => scenes[page] ?? [["Closed", rest]]; // pages without their own
  await (navigator as unknown as { getBattery?: () => Promise<unknown> }).getBattery?.().catch(() => {}); // wait for the battery, so the pill is never shown half filled
  await new Promise((done) => setTimeout(done, 300)); // and let the pill reach its width
  const { testControl } = await import("./popups/music"); // the pretend player
  control = testControl; // the stub above can reach it now
  Object.assign(window, {
    islandSeek: (share: number) => testControl("seek", share * 200000), // the settings window drags the Music tab time line
    islandClick: () => { // a click on the preview (Appearance page only): open on Home, or close again
      if (current !== "island") return; // the other pages stay for looking only
      if (state.mode === "open") return closeForDrop(); // it was open: close it
      tab("home")(); // it was resting: open it on Home
    },
    islandScenes: (page: string) => list(page).map(([name]) => name), // the buttons the settings window shows
    islandPlay: (page: string, index: number) => { // clear the stage, then play one scene
      current = page; // which page asks
      document.documentElement.dataset.page = page; // the style rules above look at this
      dispatchEvent(new StorageEvent("storage", { key: "islet-settings" })); // read the settings again with this page's changes
      timer.setMode("timer"); timer.pressReset(); // stop the sample timer first, or its pill comes straight back
      n.download?.("video.mp4", "stalled"); // forget the sample download, or its pop-up comes straight back
      endAllActivities(); // every pop-up and pill of the scene before (a hand-written list of names missed the download)
      for (const off of ["musicOff", "gamemodeOff", "discordOff"]) n[off]?.();
      closeForDrop();
      hideVoiceStatus(); // forget the voice state shown before
      emit("cursor-pos", [0, 500]);
      clearTimeout(waiting); // a scene still waiting from the page before must not start on this one
      waiting = window.setTimeout(list(page)[index][1], 350); // start this scene
    },
  });
}
