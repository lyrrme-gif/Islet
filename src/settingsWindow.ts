import { INTRO_WORD } from "./popups/introWord"; // the hand-written name, the same drawing as the startup animation
// The dictation history panel (task 142).
import { makeDictationLog } from "./dictationLog";
// The memory list.
import { makeMemoryPanel } from "./memory";
// The WhatsApp link box (task 147).
import { makeWhatsappPanel } from "./whatsappPanel";
// THE SETTINGS WINDOW PAGE. It draws the sidebar (from SECTIONS) and the rows of the chosen section (from settingsOf), and writes every change with setSetting. It knows nothing about the island: the island will listen to the same store later (step 4).

// Bring in the sections and the helper that gives the settings of one section.
import type { Setting } from "./settings";
// The pages (sidebar entries) and which setting goes where.
import { PAGES, settingsOn, searchSettings } from "./settingsPages";
// The live stage with the real island.
import { showStage, live, PILL_PLACES } from "./settingsStage"; // live = "the user is dragging", shared with the sliders
// Bring in the games panel (the list of games under the Game mode settings) and the function that tells us when the list changes.
import { makeGamesPanel } from "./gamesPanel";
// Bring in onGamesChange: it calls us when the game list changes, here or in the island window.
import { onGamesChange } from "./gameList";
// Bring in the app list panel of the Music page, and the function that tells us when that list changes.
import { makeMusicPanel, makeLyricsInfo } from "./musicPanel";
// Bring in onAppsChange.
import { onAppsChange } from "./musicList";
// Bring in how the settings are arranged in cards and which control each one gets.
import { groupOf, controlOf } from "./settingsGroups";
// The colour themes' paintings, drawn small in the theme tiles.
import { PAINTS, scenePreview } from "./paint";
// The editor that builds a list of buttons by choosing them, and what is on the edge docks.
import { makeListEditor, type Choice } from "./listEditor";
import { BUILTIN, MAX_ITEMS, loadItems, saveValues, type Side } from "./edgeItems";
// invoke = call a Rust command (the folder window).
import { invoke } from "@tauri-apps/api/core";
// Bring in the store: read the current value, change one, reset one, reset all, and hear about changes.
import { SETTINGS } from "./settings"; // every setting (to offer only the real screens)
import { loadSettings, getSetting, setSetting, resetSetting, resetAllSettings, onSettingChange } from "./settingsStore";

// Find an element on the page by its id. If it is missing the page is broken, so we stop with a clear message instead of failing later.
function byId<T extends HTMLElement>(id: string): T {
  // Ask the page for the element.
  const element = document.getElementById(id);
  // Not found: stop and say which one.
  if (!element) throw new Error("settings.html has no element with id " + id);
  // Found: hand it back (we trust the caller that it is the right kind of element).
  return element as T;
}

// The three boxes we fill, and the big reset button.
const sidebar = byId<HTMLElement>("sidebar");
// The big title of the chosen section.
const pageTitle = byId<HTMLElement>("page-title");
// The box that holds the rows.
const rows = byId<HTMLElement>("rows");
// The "Reset all settings" button.
const resetAllButton = byId<HTMLButtonElement>("reset-all");

// Which section is open now. It starts with the first one (Island).
let currentSection: string = PAGES[0].id;
// What is typed in the search box ("" = not searching).
let search = "";

// Make a small element with a CSS class and some text. A helper so the code below stays short.
function make<K extends keyof HTMLElementTagNameMap>(tag: K, className?: string, text?: string): HTMLElementTagNameMap[K] {
  // Create the element.
  const element = document.createElement(tag);
  // Give it the class (when there is one).
  if (className) element.className = className;
  // Give it the text (when there is one). textContent is safe: it never reads text as HTML.
  if (text !== undefined) element.textContent = text;
  // Hand it back.
  return element;
}

// Things on the open page that can refresh themselves without rebuilding the page (sliders, the edge preview). Used while the user is dragging.
let syncers: (() => void)[] = [];

// A choice drawn as a row of buttons, the chosen one filled in.
function makeSegments(setting: Setting): HTMLElement {
  // Look and theme are picked from little pictures.
  const tiles = setting.id === "look" || setting.id === "theme";
  // The box around the buttons.
  const box = make("div", setting.id === "theme" ? "tiles themes" : tiles ? "tiles" : "seg"); // theme tiles have a bigger little island
  // One button per option.
  for (const option of setting.options ?? []) {
    // The button, marked when it is the current value.
    const button = make("button", getSetting(setting.id) === option.value ? "on" : "", option.label);
    // A plain button.
    button.type = "button";
    // A click chooses it.
    button.addEventListener("click", () => setSetting(setting.id, option.value));
    // Into the box.
    // The picture goes above the words (the CSS draws it from the value).
    if (tiles) {
      const picture = make("i");
      picture.dataset.v = option.value;
      if (PAINTS.includes(option.value)) picture.innerHTML = scenePreview(option.value); // the theme's own scene
      button.prepend(picture);
    }
    box.append(button);
  }
  // Done.
  return box;
}

// An on / off switch for a choice whose values are "on" and "off".
function makeToggle(setting: Setting): HTMLElement {
  // Is it on now?
  const on = getSetting(setting.id) === "on";
  // The switch is a button (the css draws the track and the knob).
  const button = make("button", on ? "switch on" : "switch");
  // A plain button.
  button.type = "button";
  // Tell screen readers it is a switch, its state and its name.
  button.setAttribute("role", "switch");
  button.setAttribute("aria-checked", String(on));
  button.setAttribute("aria-label", setting.label);
  // A click flips it.
  button.addEventListener("click", () => setSetting(setting.id, on ? "off" : "on"));
  // Done.
  return button;
}

// A slider for a number, with the value written next to it.
function makeSlider(setting: Setting): HTMLElement {
  // The box around the slider and its number.
  const box = make("div", "slider");
  // The slider itself.
  const input = make("input");
  input.type = "range";
  // Its limits and step.
  input.min = String(setting.min ?? 0);
  input.max = String(setting.max ?? 100);
  input.step = String(setting.step ?? 1);
  // Its name for screen readers.
  input.setAttribute("aria-label", setting.label);
  // The written value.
  const out = make("span", "slider-value");
  // Show the stored value on both.
  const sync = (): void => {
    input.value = String(getSetting(setting.id));
    out.textContent = `${getSetting(setting.id)} ${setting.unit ?? ""}`;
  };
  sync();
  // Refresh it too when something else changes the value during a drag.
  syncers.push(sync);
  // While it moves: save at once (the real island follows live), without rebuilding the page.
  input.addEventListener("input", () => {
    live.busy = true;
    setSetting(setting.id, Number(input.value));
    sync();
  });
  // Let go (or left with the keyboard): the page may rebuild again.
  for (const type of ["change", "pointerup", "pointercancel", "blur"]) input.addEventListener(type, () => (live.busy = false));
  // Done.
  box.append(input, out);
  return box;
}

// What a shortcut pill button can be, besides an app, file, folder or link. The values are the words shortcuts.ts understands.
const SHORTCUT_CHOICES: Choice[] = [
  { value: "shazam", label: "Shazam (find the song)" },
  { value: "record", label: "Record (start / stop)" },
  { value: "home", label: "Home tab" },
  { value: "music", label: "Music tab" },
  { value: "timer", label: "Timer tab" },
  { value: "todo", label: "To-do tab" },
  { value: "calendar", label: "Calendar tab" }, // opens the Calendar tab
  { value: "clipboard", label: "Clipboard tab" },
  { value: "tab:record", label: "Record tab" },
  { value: "controls", label: "Controls tab" },
];

// The list of buttons of one shortcut side. The saved value stays one text with | between the words.
function makeButtons(setting: Setting): HTMLElement {
  const read = (): string[] => String(getSetting(setting.id)).split("|").map((word) => word.trim()).filter(Boolean);
  return makeListEditor({ read, write: (values) => setSetting(setting.id, values.join("|")), choices: SHORTCUT_CHOICES, apps: true, max: 8 });
}

// A folder setting: the chosen folder and a button that opens the Windows folder window.
function makeFolder(setting: Setting): HTMLElement {
  const box = make("div", "folder");
  const chosen = String(getSetting(setting.id));
  const path = make("span", "folder-path", chosen || (setting.id === "recordFolder" ? "OBS's own folder" : "Default folder"));
  path.title = chosen;
  const choose = make("button", "reset", "Choose folder...");
  choose.type = "button";
  choose.addEventListener("click", () => {
    // null = the window was closed without choosing.
    invoke<string | null>("pick_path", { kind: "folder" })
      .then((folder) => folder && setSetting(setting.id, folder))
      .catch(() => (path.textContent = "Restart the app and try again"));
  });
  box.append(path, choose);
  return box;
}

// The API keys of one provider (task 103): a password box with Add, and one line with its own Remove for every saved key. The key goes straight to Rust (enginekeys.rs) and is never stored in the settings or read back.
function makeKey(setting: Setting): HTMLElement {
  // The provider name is the end of the setting id ("engineKey_openai" -> "openai").
  const provider = setting.id.replace("engineKey_", "");
  // The box around the parts.
  const box = make("div", "keybox");
  // The password box (what is typed is hidden).
  const input = make("input");
  input.type = "password";
  // Do not let the browser fill in or remember it.
  input.autocomplete = "off";
  // A hint inside the empty box.
  input.placeholder = "Paste the key here";
  // The line that says if a key is set.
  const status = make("span", "keystatus", "Checking...");
  // One line for every saved key.
  const list = make("div", "keylist");
  // Ask Rust for the saved keys (only their last 4 characters) and draw them.
  const refresh = (): void => {
    invoke<Record<string, [number, string][]>>("engine_key_status")
      .then((all) => {
        const keys = all[provider] ?? [];
        // How many are saved.
        status.textContent = keys.length === 0 ? "No key" : keys.length === 1 ? "1 key saved" : keys.length + " keys saved";
        // The colour follows (css .keystatus.set).
        status.classList.toggle("set", keys.length > 0);
        list.replaceChildren(...keys.map(([slot, end]) => {
          const row = make("div", "keyrow");
          // Delete this one key only.
          const remove = make("button", "reset", "Remove");
          remove.type = "button";
          remove.addEventListener("click", () => {
            invoke("engine_key_remove", { provider, slot })
              .then(refresh)
              .catch((error) => (status.textContent = String(error)));
          });
          row.append(make("span", "keystatus", "•••• " + end), remove);
          return row;
        }));
      })
      // Rust is not there (a plain browser): say so instead of lying.
      .catch(() => (status.textContent = "Needs the app"));
  };
  // Add: send the typed key to Rust, empty the box (so the key is not left on screen), then redraw.
  const save = make("button", "reset", "Add");
  save.type = "button";
  save.addEventListener("click", () => {
    // Nothing typed: nothing to save.
    if (!input.value.trim()) return;
    invoke("engine_key_add", { provider, key: input.value })
      .then(() => {
        input.value = "";
        refresh();
      })
      .catch((error) => (status.textContent = String(error)));
  });
  // Enter in the box = Add.
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") save.click();
  });
  // Put the parts into the box, and show the real status.
  box.append(input, save, status, list);
  refresh();
  // Done.
  return box;
}

// The Test button of the engine (task 103): asks the chosen provider and model for one tiny answer and writes the answer (or the error) next to the button.
function makeTest(): HTMLElement {
  // The box around the parts.
  const box = make("div", "keybox");
  // The button.
  const button = make("button", "reset", "Test");
  button.type = "button";
  // The line that shows the result.
  const result = make("span", "keystatus");
  // A click starts the test.
  button.addEventListener("click", () => {
    // Which provider is chosen, and its model name.
    const provider = String(getSetting("engineProvider"));
    const model = String(getSetting("engineModel_" + provider));
    // Show that we are waiting, and do not let a second click start another test.
    result.textContent = "Asking " + provider + "...";
    result.classList.remove("set");
    button.disabled = true;
    // Rust makes the call (with the locked key) and sends back the answer or an error text.
    invoke<string>("engine_test", { provider, model })
      .then((answer) => {
        result.textContent = "Works: " + answer;
        result.classList.add("set");
      })
      .catch((error) => (result.textContent = String(error)))
      // Either way the button works again.
      .finally(() => (button.disabled = false));
  });
  // Put them into the box.
  box.append(button, result);
  // Done.
  return box;
}

// The card with the buttons of one edge dock.
function dockCard(side: Side): HTMLElement[] {
  const card = make("div", "card");
  const row = make("div", "row stack");
  row.append(
    makeListEditor({
      read: () => loadItems(side).map((item) => (item.kind === "app" ? item.target : item.kind)),
      // The island window hears the change through the browser storage; this page redraws itself.
      write: (values) => {
        saveValues(side, values);
        renderPage();
      },
      choices: side === "right" ? BUILTIN : [],
      apps: side === "left",
      max: MAX_ITEMS,
    }),
  );
  card.append(row);
  return [make("h2", "group", side === "left" ? "Left dock buttons" : "Right dock buttons"), card];
}

// A suggestion list for a model box of the engine (task 136): when the box is clicked, it asks Rust for the models the key can really use and offers them. Typing still works for any name.
const modelLists = new Map<string, string[]>();
function attachModelList(input: HTMLInputElement, provider: string): void {
  // The browser's own suggestion list, tied to the box by its id.
  const list = document.createElement("datalist");
  list.id = "models-" + provider;
  input.setAttribute("list", list.id);
  input.after(list);
  // Fill the list with names.
  const fill = (names: string[]) => {
    list.replaceChildren(...names.map((name) => { const o = document.createElement("option"); o.value = name; return o; }));
  };
  // The name that was in the box before the click (so it can come back).
  let before = "";
  // A click into the box: empty it (the browser only shows ALL suggestions for an empty box) and load the names once.
  input.addEventListener("focus", () => {
    before = input.value;
    input.placeholder = before;
    input.value = "";
    const known = modelLists.get(provider);
    if (known) fill(known);
    else invoke<string[]>("engine_models", { provider }).then((names) => { modelLists.set(provider, names); fill(names); }).catch((error) => { input.placeholder = String(error).slice(0, 90); });
  });
  // Leaving the box empty keeps the old name: stop the save before the normal save below hears it.
  input.addEventListener("change", (event) => {
    if (input.value.trim() === "") { input.value = before; event.stopImmediatePropagation(); }
  });
  // Leaving without any change: the old name comes back too.
  input.addEventListener("blur", () => { if (input.value.trim() === "") input.value = before; });
}
// Build the control (number box, text box or choice list) for one setting.
function makeControl(setting: Setting): HTMLElement {
  // The special looks: asked for by the setting itself, or chosen from its kind (settingsGroups.ts).
  const look = controlOf(setting);
  if (look === "segments") return makeSegments(setting);
  if (look === "toggle") return makeToggle(setting);
  if (look === "slider") return makeSlider(setting);
  if (look === "buttons") return makeButtons(setting);
  if (look === "folder") return makeFolder(setting);
  // An engine API key (task 103).
  if (look === "key") return makeKey(setting);
  // The engine Test button (task 103).
  if (look === "test") return makeTest();
  // The dictation history and totals (task 142).
  if (look === "dictlog") return makeDictationLog();
  // What Islet remembers (task 143).
  if (look === "memory") return makeMemoryPanel();
  // The WhatsApp link: state, QR code, Log out (task 147).
  if (look === "whatsapp") return makeWhatsappPanel();
  // A number setting: a number box.
  if (setting.kind === "number") {
    // Create the box.
    const input = make("input");
    // It is a number box (with arrows).
    input.type = "number";
    // Copy the limits and the step from the setting (when it has them), so the arrows respect them.
    if (setting.min !== undefined) input.min = String(setting.min);
    // The biggest value.
    if (setting.max !== undefined) input.max = String(setting.max);
    // How much one arrow click changes the value.
    if (setting.step !== undefined) input.step = String(setting.step);
    // Show the current value.
    input.value = String(getSetting(setting.id));
    // "change" fires when the user finishes typing or clicks an arrow (not after every key), so a half-typed number is never rejected.
    input.addEventListener("change", () => {
      // Turn the typed text into a number and let the store make it safe (limits) and save it.
      setSetting(setting.id, Number(input.value));
      // Show the value the store really kept (for example the limit when the user typed too much).
      input.value = String(getSetting(setting.id));
    });
    // Done: the number box.
    return input;
  }
  // A text setting: a one-line text box.
  if (setting.kind === "text") {
    // Create the box.
    const input = make("input");
    // It is a plain text box.
    input.type = setting.secret ? "password" : "text";
    // Show the current value.
    input.value = String(getSetting(setting.id));
    // Do not let the browser guess or fill things in (ids and secrets are not words).
    input.autocomplete = "off";
    // The engine model boxes offer the models the key can use (task 136).
    if (setting.id.startsWith("engineModel_")) attachModelList(input, setting.id.slice("engineModel_".length));
    // "change" fires when the user leaves the box or presses Enter, so a half-pasted text is never saved.
    input.addEventListener("change", () => {
      // Send the text to the store, which cleans and saves it.
      setSetting(setting.id, input.value);
      // Show what the store really kept (for example without stray spaces).
      input.value = String(getSetting(setting.id));
    });
    // Done: the text box.
    return input;
  }
  // A choice setting: a drop-down list.
  const select = make("select");
  // Add one entry per allowed option.
  for (const option of setting.options ?? []) {
    // The entry shows the label and carries the value.
    const entry = make("option", undefined, option.label);
    // The value the store will receive.
    entry.value = option.value;
    // Put it into the list.
    select.append(entry);
  }
  // Select the current value.
  select.value = String(getSetting(setting.id));
  // When the user picks another entry, send it to the store.
  select.addEventListener("change", () => setSetting(setting.id, select.value));
  // Done: the drop-down.
  return select;
}

// Build one row: label (and help) on the left, control + unit + reset button on the right.
function makeRow(setting: Setting): HTMLElement {
  // The row box. A list of buttons needs the whole width, under its label.
  // Picture tiles need the full width.
  const wide = setting.id === "look" || setting.id === "theme";
  const row = make("div", wide || setting.control === "buttons" || setting.control === "dictlog" || setting.control === "whatsapp" ? "row stack" : "row");
  // The left part.
  const left = make("div");
  // The label text.
  left.append(make("div", undefined, setting.label));
  // The help text, only when the setting has one.
  if (setting.help) left.append(make("div", "help", setting.help));
  // The right part.
  const control = make("div", "control");
  // The number box or the drop-down.
  control.append(makeControl(setting));
  // The unit (for example px), or an empty space so the reset buttons line up. A slider writes its unit itself.
  if (!controlOf(setting)) control.append(make("span", "unit", setting.unit ?? ""));
  // The small reset button of this row (a key row has none: its own Remove button does that job, and a key is not a setting value).
  const reset = make("button", "reset", "Reset");
  // A button inside no form: say so, so it never tries to submit anything.
  reset.type = "button";
  // Put this one setting back to its default (the store announces the change, which redraws the rows).
  reset.addEventListener("click", () => resetSetting(setting.id));
  // Put the reset button into the right part (not for a key row).
  if (setting.control !== "key" && setting.control !== "test" && setting.control !== "dictlog" && setting.control !== "whatsapp") control.append(reset);
  // Put both parts into the row.
  row.append(left, control);
  // Done.
  return row;
}

// Draw the sidebar: one button per section, the open one marked.
// The search box is built once, so typing never loses the cursor.
const searchBox = make("input");
searchBox.type = "search";
searchBox.placeholder = "Search settings";
searchBox.addEventListener("input", () => {
  search = searchBox.value.trim();
  renderPage();
});
// One line under the page title.
const about = make("p");
about.id = "page-about";
pageTitle.after(about);

function renderSidebar(): void {
  // Remove the old buttons.
  // Only the list under the search box is rebuilt.
  if (!searchBox.isConnected) sidebar.append(searchBox, make("div"));
  const list = sidebar.lastElementChild as HTMLElement;
  list.replaceChildren();
  let head = "";
  for (const page of PAGES) {
    // A new heading starts.
    if (page.head !== head) list.append(make("h3", undefined, (head = page.head)));
    const button = make("button", page.id === currentSection ? "active" : "");
    button.type = "button";
    button.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true" data-group="${page.head}"><path d="${page.icon}"/></svg>`;
    button.append(page.label);
    button.addEventListener("click", () => {
      // Choosing a page ends a search.
      currentSection = page.id;
      search = searchBox.value = "";
      render();
    });
    list.append(button);
  }
}

// Draw the right side: the title and the rows of the open section.
function renderPage(): void {
  // Find the open section's entry to read its label.
  const page = PAGES.find((entry) => entry.id === currentSection)!;
  pageTitle.textContent = search ? "Search" : page.label;
  about.textContent = search ? `Settings matching "${search}"` : page.about;
  rows.replaceChildren();
  syncers = [];
  // The real island on top (not while searching, and not where it would show nothing about the page).
  showStage(rows, search || page.id === "visibility" || page.id === "wallpaper" || page.id === "windows" || page.id === "desktop" ? "" : page.id);
  // Searching: just the matching rows from every page.
  if (search) {
    const card = make("div", "card");
    for (const setting of searchSettings(search)) if (!PILL_PLACES.includes(setting.id)) card.append(makeRow(setting));
    rows.append(card.childElementCount ? card : make("p", undefined, "Nothing found."));
    return;
  }
  // The cards made so far, by group name.
  const cards = new Map<string, HTMLElement>();
  // Give the card of a group; the first time, write its small heading and make the card.
  const cardOf = (name: string): HTMLElement => {
    // Already made?
    let card = cards.get(name);
    // No: heading, then an empty card, both at the end of the page.
    if (!card) {
      card = make("div", "card");
      rows.append(make("h2", "group", name), card);
      cards.set(name, card);
    }
    // Hand it back.
    return card;
  };
  // One row per setting of this section.
  for (const setting of settingsOn(currentSection)) {
    // The places of the parts on the idle and music pills are edited on the real pill in the preview: no row for them.
    if (PILL_PLACES.includes(setting.id)) continue;
    // The card of this setting.
    const card = cardOf(groupOf(setting));
    // The normal row.
    card.append(makeRow(setting));
  }
  // The Edge docks page: the two button lists come right after the card with the on / off switches.
  if (currentSection === "edge") cards.get("Docks")?.after(...dockCard("left"), ...dockCard("right"));
  // The Game mode page also holds the list of games, under the settings (it redraws this page when it needs to show something new).
  if (currentSection === "gamemode") rows.append(makeGamesPanel(renderPage));
  // The Music page also holds the list of apps.
  if (currentSection === "music") rows.append(makeMusicPanel(), makeLyricsInfo()); // and, last, how the lyrics work
}

// Draw everything.
function render(): void {
  // The left side.
  renderSidebar();
  // The right side.
  renderPage();
}

// Load the saved values first, so the rows show what was really saved.
loadSettings();
// Draw the window for the first time.
render();
// The island screen list: only the screens this PC really has. Asked from Rust, then drawn again.
invoke<{ main: boolean; width: number; height: number }[]>("screen_list").then((screens) => {
  const setting = SETTINGS.find((entry) => entry.id === "islandScreen")!;
  const others = screens.map((screen, i) => ({ screen, value: String(i + 1) })).filter((entry) => !entry.screen.main);
  setting.options = [{ value: "main", label: `Main screen` }, ...others.map((entry) => ({ value: entry.value, label: `Screen ${entry.value} (${entry.screen.width} × ${entry.screen.height})` })), { value: "follow", label: "Follow the cursor" }];
  render();
}).catch(() => {});
// Whenever a setting changes (a reset, or later another window), redraw so every box shows the true value.
onSettingChange(() => {
  // While the user drags a slider or a preview dock, only refresh the values (rebuilding would drop what is under the mouse).
  if (live.busy) for (const sync of syncers) sync();
  else renderPage();
});
// Redraw when the game list changes (a scan finished, a game switched off or removed).
onGamesChange(() => renderPage());
// Redraw when the music app list changes (a new app played, or one was switched).
onAppsChange(() => renderPage());
// "Reset all settings": put every setting back to its default.
resetAllButton.addEventListener("click", () => resetAllSettings());

// The close button (the window has no title bar). The import is here so a plain browser without Tauri can still draw the page.
document.getElementById("close")?.addEventListener("click", () => {
  // Ask Tauri to close this window; the tray menu opens a new one.
  import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().close()).catch(() => {});
});

// Write the name in the top left corner.
document.getElementById("brand")!.innerHTML = INTRO_WORD; // white, like in the startup animation
