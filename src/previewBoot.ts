// previewBoot.ts: the REAL island running inside the settings window (index.html?preview). It is a copy that can change nothing: no Rust calls, nothing saved.

const callbacks: ((event: unknown) => void)[] = []; // the page's event listeners
const heard = new Map<string, number[]>(); // event name -> listeners
const emit = (name: string, payload: unknown) => heard.get(name)?.forEach((id) => callbacks[id]({ event: name, id, payload })); // play the part of Rust

export async function startPreview(): Promise<void> {
  let current = "island"; // the settings page being previewed
  const forced = (): Record<string, string | number> => ({ // what the preview changes in your settings (only in this frame, never saved)
    islandVisibility: "always", islandAppHide: "off", islandFullscreenHide: "off", idleLook: "mini", idleSeconds: 3600, // the preview never hides
    shortcutsMode: current === "shortcuts" ? "always" : "off", // shortcut pills only on their own page
    ...(current === "edge" ? {} : { edgeLeft: "off", edgeRight: "off" }), // edge docks only on their own page
  });
  const read = Storage.prototype.getItem; // the real way to read storage
  const { INTRO_WORD } = await import("./popups/introWord"); // the hand-written word, for the empty Home
  Storage.prototype.getItem = function (key: string) { // every read in this frame goes through here
    const text = read.call(this, key); // what is really saved
    if (key === "islet-home-layout") return "[]"; // no widgets in the preview: Home is empty (your saved layout is not touched)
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
    document.documentElement.style.background = `url(${wall.toDataURL()}) 0 0 / 100% 100%`; // the same picture as the page's background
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
  const stub = { // stands in for Rust: only remembers who listens
    transformCallback: (run: (event: unknown) => void) => callbacks.push(run) - 1,
    invoke: async (command: string, args?: { event?: string; handler?: number; x?: number; y?: number; w?: number; h?: number }) => {
      if (command === "plugin:event|listen") heard.set(args!.event!, [...(heard.get(args!.event!) ?? []), args!.handler!]);
      if (command === "glass_set_region") { // the glass chose its piece of the desktop
        region = { x: args!.x!, y: args!.y!, w: args!.w!, h: args!.h! }; // remember it
        setTimeout(() => emit("glass:frame", null), 60); // and say a picture is ready
      }
      return null;
    },
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
  };
  Object.assign(window, { isletStub: stub }); // Tauri locks its own name inside the app, so vite.config.ts makes the Tauri code look here first
  Storage.prototype.setItem = Storage.prototype.removeItem = Storage.prototype.clear = () => {}; // this frame never saves (the settings window still does)
  paint(); // the desktop picture must exist before the island starts
  addEventListener("resize", paint); // and follows the frame's size
  await import("./main"); // the real island
  const { endActivity } = await import("./activities"); // to clear pop-ups
  const { openIsland, closeForDrop } = await import("./notch"); // open / close
  const { setTab } = await import("./tabs/tabs"); // choose a tab
  const { state } = await import("./state"); // is the island open?
  const n = (window as unknown as { notch: Record<string, (...a: unknown[]) => void> }).notch; // the console tests

  const style = document.createElement("style"); // one extra rule for this frame
  style.textContent = "html,body{overflow:hidden!important}" // no scrollbars in the preview
    + "html[data-page=edge] body *{visibility:hidden!important}html[data-page=edge] .ed-dock,html[data-page=edge] .ed-dock *{visibility:visible!important}" // the Edge docks page shows the docks alone
    + "html[data-page=edge] .ed-dock:not(.away){transform:none!important;transition:none!important}"; // and keeps them slid out
  style.textContent += ".home>:not(.preview-word){display:none!important}" // the empty Home: no Edit button, no tiles
    + ".preview-word{position:absolute;inset:0;display:flex;align-items:center;justify-content:center}" // the word sits in the middle
    + ".preview-word svg{width:148px;height:70px;fill:none;stroke:#fff;stroke-width:3.2;stroke-linecap:round;stroke-linejoin:round;filter:drop-shadow(0 0 0.5px #fff)}"; // drawn like the name in the settings corner
  document.head.append(style); // switch it on
  const word = document.createElement("div"); // the box for the word
  word.className = "preview-word"; // styled above
  word.innerHTML = INTRO_WORD; // "islet"
  document.querySelector(".home")?.append(word); // inside Home, so other tabs do not show it

  const tab = (id: string) => () => { openIsland(); setTab(id); }; // the open island on one tab
  const rest = () => {}; // just the closed island
  const scenes: Record<string, [string, () => void][]> = {
    island: [["Closed", rest]], // Appearance page: just the island
    edge: [["Your docks", rest]], // the two real docks
    idle: [["Your closed pill", rest]],
    popups: [["Volume", () => n.volume(0.6, false)], ["Brightness", () => n.brightness(0.8)], ["Bluetooth", () => n.bluetooth("WH-1000XM5", true)], ["Charging", () => n.power("charging", 0.54)], ["Wi-Fi", () => n.wifi("Home", true)], ["Caps Lock", () => n.lockkey(true)], ["Prayer", () => n.alert("prayer")], ["Message", () => n.notification("WhatsApp", "Sara", "See you at 6?")], ["Download", () => n.download("video.mp4")]],
    music: [["Playing", () => n.music()], ["Paused", () => n.music("paused")], ["Music tab", () => { n.music(); tab("music")(); }]],
    gamemode: [["In a game", () => n.gamemode()]],
    discord: [["Voice call", () => n.discord(4)]],
    tabs: [["Home", tab("home")], ["Controls", tab("controls")], ["To-do", tab("todo")]],
    home: [["Home", tab("home")]],
    clipboard: [["Clipboard tab", tab("clipboard")], ["Copied", () => n.copied("text")]],
    timer: [["Timer tab", tab("timer")]],
    record: [["Record tab", tab("record")]],
    voice: [["Subtitle", () => n.subtitle("Opening Spotify")]],
  };
  const list = (page: string) => scenes[page] ?? [["Closed", rest]]; // pages without their own
  Object.assign(window, {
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
      ["alert","bluetooth","brightness","copied","discord","downloads","engine-chip","gamemode","intro","lockkeys","music","notifications","power","record","shazam","timer","todo-reminder","volume","whatsapp","wifi"].forEach((id) => endActivity(id));
      for (const off of ["musicOff", "gamemodeOff", "discordOff"]) n[off]?.();
      closeForDrop();
      emit("cursor-pos", [0, 500]);
      setTimeout(list(page)[index][1], 350);
    },
  });
}
