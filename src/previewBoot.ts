// previewBoot.ts: the REAL island running inside the settings window (index.html?preview). It is a copy that can change nothing: no Rust calls, nothing saved.

const callbacks: ((event: unknown) => void)[] = []; // the page's event listeners
const heard = new Map<string, number[]>(); // event name -> listeners
const emit = (name: string, payload: unknown) => heard.get(name)?.forEach((id) => callbacks[id]({ event: name, id, payload })); // play the part of Rust

export async function startPreview(): Promise<void> {
  const stub = { // stands in for Rust: only remembers who listens
    transformCallback: (run: (event: unknown) => void) => callbacks.push(run) - 1,
    invoke: async (command: string, args?: { event?: string; handler?: number }) => {
      if (command === "plugin:event|listen") heard.set(args!.event!, [...(heard.get(args!.event!) ?? []), args!.handler!]);
      return null;
    },
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
  };
  Object.defineProperty(window, "__TAURI_INTERNALS__", { value: stub, configurable: true }); // throws if it cannot be replaced, so nothing real is ever called
  Storage.prototype.setItem = Storage.prototype.removeItem = Storage.prototype.clear = () => {}; // this frame never saves (the settings window still does)
  await import("./main"); // the real island
  const { endActivity } = await import("./activities"); // to clear pop-ups
  const { openIsland, closeForDrop } = await import("./notch"); // open / close
  const { setTab } = await import("./tabs/tabs"); // choose a tab
  const n = (window as unknown as { notch: Record<string, (...a: unknown[]) => void> }).notch; // the console tests

  const desk = document.createElement("div"); // a pretend desktop behind the island
  desk.id = "desk";
  desk.innerHTML = "<div class=app><i></i></div><div class=bar><b></b><b></b><b></b><b></b></div>"; // an app window and a taskbar
  const style = document.createElement("style");
  style.textContent = "html{background:radial-gradient(70% 90% at 15% 110%,#2f8cff,transparent 65%),radial-gradient(60% 80% at 90% 0,#8a6cff,transparent 65%),#101a38}#desk{position:fixed;inset:0;z-index:-1}#desk .app{position:absolute;inset:14px 90px 62px;border-radius:12px;background:#e9edf5;opacity:0;transform:scale(.96);transition:.35s}#desk .app i{display:block;height:34px;background:#cfd6e6;border-radius:12px 12px 0 0}#desk.in-app .app{opacity:1;transform:none}#desk .bar{position:absolute;left:0;right:0;bottom:0;height:42px;display:flex;justify-content:center;align-items:center;gap:10px;background:rgba(14,16,24,.75)}#desk .bar b{width:22px;height:22px;border-radius:6px;background:#7cc4ff}";
  document.head.append(style);
  document.body.append(desk);

  addEventListener("mousemove", (e) => emit("cursor-pos", [e.clientX, e.clientY])); // your mouse is the island's cursor: the water swells, touch-hide works
  document.documentElement.addEventListener("mouseleave", () => emit("cursor-pos", [0, 380])); // and it leaves again

  const inApp = (yes: boolean) => { desk.classList.toggle("in-app", yes); emit("foreground-desktop", !yes); }; // an app comes to the front, or not
  const tab = (id: string) => () => { openIsland(); setTab(id); }; // the open island on one tab
  const rest = () => {}; // just the closed island
  const scenes: Record<string, [string, () => void][]> = {
    island: [["Closed", rest], ["Open", tab("home")], ["Volume", () => n.volume(0.6, false)]],
    visibility: [["On the desktop", rest], ["In an app", () => inApp(true)], ["Cursor touches it", () => { inApp(true); setTimeout(() => emit("cursor-pos", [innerWidth / 2, 10]), 700); }]],
    idle: [["Your closed pill", rest]],
    wallpaper: [["Wallpaper tab", tab("wallpaper")], ["Closed", rest]],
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
  const list = (page: string) => scenes[page] ?? [["Closed", rest], ["Open", tab("home")]]; // pages without their own
  Object.assign(window, {
    islandScenes: (page: string) => list(page).map(([name]) => name), // the buttons the settings window shows
    islandPlay: (page: string, index: number) => { // clear the stage, then play one scene
      ["alert","bluetooth","brightness","copied","discord","downloads","engine-chip","gamemode","intro","lockkeys","music","notifications","power","record","shazam","timer","todo-reminder","volume","whatsapp","wifi"].forEach((id) => endActivity(id));
      for (const off of ["musicOff", "gamemodeOff", "discordOff"]) n[off]?.();
      closeForDrop();
      inApp(false);
      emit("cursor-pos", [0, 380]);
      setTimeout(list(page)[index][1], 350);
    },
  });
}
