// search.ts: the search result cards on the island. Each kind has its own look: YouTube = a wall of video covers, movies = a poster with its story and where to watch, the web = a top answer and more below.
import { invoke } from "@tauri-apps/api/core"; // call Rust
import { registerActivity, showActivity, endActivity } from "../activities"; // the island manager
import { registerEngineAction } from "../engineActions"; // voice tools
import { str } from "./args"; // read the model's arguments

type Service = { name: string; logo: string; url: string }; // one "watch on" button
type Card = { title: string; line: string; image: string; url: string; snippet?: string; found?: boolean; services?: Service[] };
type Kind = "youtube" | "movies" | "web";
let cards: Card[] = []; // what is on screen now
let kind: Kind = "web"; // which look
let picked = 0; // the movie shown big
const box = document.createElement("div"); // the card
box.id = "search-cards";

// The size the island needs: every look has its own (the same numbers as search.css).
function size(): { width: number; height: number } {
  const count = cards.length || 4; // while searching: room for four
  if (kind === "youtube") return { width: 400, height: 42 + Math.ceil(count / 2) * 108 }; // two covers in a row
  if (kind === "movies") return { width: 440, height: count > 1 ? 292 : 218 }; // the small posters need a row
  return { width: 420, height: 140 + (count - 1) * 40 }; // the top answer, then one line each
}
registerActivity({ id: "search-cards", priority: 9, waits: true, answer: true, ms: 30000, element: box, size });

// One element (textContent, so web text can never run as code).
function el<T extends keyof HTMLElementTagNameMap>(tag: T, cls: string, text = ""): HTMLElementTagNameMap[T] {
  const e = document.createElement(tag); e.className = cls; e.textContent = text; return e;
}
// A picture. One that cannot load stays an empty grey box.
function picture(cls: string, src: string): HTMLImageElement {
  const img = el("img", cls); img.alt = "";
  if (src) img.src = src;
  img.onerror = () => img.removeAttribute("src");
  return img;
}
// Open an address in the browser and close the card.
function go(url: string): void { void invoke("shortcut_open", { target: url }); endActivity("search-cards"); }
// A button that does something (and does not also click the island behind it).
function button(cls: string, act: () => void): HTMLButtonElement {
  const b = el("button", cls);
  b.onclick = (e) => { e.stopPropagation(); act(); };
  return b;
}

// YouTube: only the covers. The number (for "play the second one") and the badge sit on them; the title shows under the cursor.
function videos(): HTMLElement {
  const grid = el("div", "sc-grid");
  cards.forEach((card, i) => {
    const tile = button("sc-video", () => go(card.url));
    tile.title = card.title;
    tile.append(picture("sc-cover", card.image), el("i", "sc-num", String(i + 1)), el("span", "sc-title", card.title), picture("sc-badge", "https://www.google.com/s2/favicons?domain=youtube.com&sz=64"));
    grid.append(tile);
  });
  return grid;
}

// Movies: the picked one big (poster, facts, story, where to watch), the others as small posters below.
function films(query: string): HTMLElement {
  const card = cards[picked];
  const all = el("div", "sc-films"), hero = el("div", "sc-hero"), info = el("div", "sc-info"), watch = el("div", "sc-watch");
  const poster = button("sc-poster", () => go(card.url)); // the poster opens the title's own page
  poster.append(picture("", card.image));
  watch.append(el("small", "", card.found ? "Watch on" : "Search on"));
  for (const service of card.services ?? []) {
    const chip = button("sc-chip", () => go(service.url));
    chip.title = service.name;
    chip.append(service.logo ? picture("", service.logo) : el("span", "", service.name)); // the app's icon; its name shows under the cursor (written out only when there is no icon)
    watch.append(chip);
  }
  info.append(el("b", "", card.title), el("small", "sc-facts", card.line), el("p", "", card.snippet ?? ""), watch);
  if (card.found) info.append(el("small", "sc-credit", "Data: JustWatch")); // TMDB asks to say where this list is from
  hero.append(poster, info);
  all.append(hero);
  if (cards.length > 1) {
    const strip = el("div", "sc-strip");
    cards.forEach((other, i) => {
      const thumb = button(i === picked ? "sc-thumb on" : "sc-thumb", () => { picked = i; draw(query, query); showActivity("search-cards"); }); // show it big, and the timer starts again
      thumb.title = other.title;
      thumb.append(picture("", other.image), el("i", "sc-num", String(i + 1)));
      strip.append(thumb);
    });
    all.append(strip);
  }
  return all;
}

// The web: the first answer large with its short text, the rest one line each.
function pages(): HTMLElement {
  const list = el("div", "sc-pages");
  cards.forEach((card, i) => {
    const row = button(i === 0 ? "sc-top" : "sc-line", () => go(card.url));
    const site = el("span", "sc-site");
    site.append(picture("", card.image), el("small", "", card.line));
    if (i === 0) row.append(site, el("b", "", card.title), el("p", "", card.snippet ?? ""), el("i", "sc-rank", "1"));
    else row.append(el("i", "sc-rank", String(i + 1)), picture("sc-fav", card.image), el("b", "", card.title), el("small", "", card.line));
    list.append(row);
  });
  return list;
}

// While searching: grey shapes where the results will be, with a light running over them.
function waiting(): HTMLElement {
  const holder = el("div", `sc-wait sc-wait-${kind}`);
  for (let i = 0; i < (kind === "youtube" ? 4 : kind === "movies" ? 2 : 3); i++) holder.append(el("span", "sc-skel"));
  return holder;
}

// Draw the heading and the look of this kind.
function draw(heading: string, query: string): void {
  const head = el("div", "sc-head");
  const google = button("sc-google", () => go(`https://www.google.com/search?q=${encodeURIComponent(query)}`)); // the same words on Google
  google.textContent = "Google ↗";
  head.append(el("span", "", heading), google);
  box.replaceChildren(head, !cards.length ? waiting() : kind === "youtube" ? videos() : kind === "movies" ? films(query) : pages());
}

// search_cards: show the card at once ("Searching"), then fill it.
registerEngineAction("search_cards", async (args) => {
  const query = str(args, "query"), asked = str(args, "kind");
  if (!query) return { ok: false, text: "There was nothing to search for." };
  kind = asked === "youtube" || asked === "movies" ? asked : "web";
  cards = []; picked = 0; box.classList.add("enter"); // "enter" = the results may fly in
  draw(`Searching “${query}”…`, query); showActivity("search-cards");
  try {
    cards = await invoke<Card[]>("search_cards", { kind, query });
    draw(query, query); showActivity("search-cards"); // new size, timer starts again
    window.setTimeout(() => box.classList.remove("enter"), 700); // picking another movie must not replay the entrance
    return { ok: true, text: cards.map((c, i) => `${i + 1}. ${c.title} (${c.line})`).join("\n") };
  } catch (error) {
    endActivity("search-cards");
    return { ok: false, text: String(error), chip: { text: String(error), icon: "cross", tone: "bad" as const } };
  }
});
// open_result: "play the second one".
registerEngineAction("open_result", (args) => {
  const card = cards[Number(args.number) - 1];
  if (!card) return { ok: false, text: "There is no result with that number." };
  go(card.url);
  return { ok: true, text: `Opened ${card.title}.` };
});
