// search.ts: the search result cards on the island (YouTube, web, movies and series).
import { invoke } from "@tauri-apps/api/core"; // call Rust
import { registerActivity, showActivity, endActivity } from "../activities"; // the island manager
import { registerEngineAction } from "../engineActions"; // voice tools
import { str } from "./args"; // read the model's arguments

type Card = { title: string; line: string; image: string; url: string };
let cards: Card[] = []; // what is on screen now
const box = document.createElement("div"); // the card list
box.id = "search-cards";
registerActivity({ id: "search-cards", priority: 9, waits: true, answer: true, ms: 30000, element: box, size: () => ({ width: 380, height: 38 + Math.max(1, cards.length) * 56 }) });

// One text element (textContent, so web text can never run as code).
function el(tag: string, cls: string, text = ""): HTMLElement {
  const e = document.createElement(tag); e.className = cls; e.textContent = text; return e;
}
// Open a result in the browser and close the card.
function open(card: Card): void { void invoke("shortcut_open", { target: card.url }); endActivity("search-cards"); }

// Draw the heading and the rows.
function draw(heading: string, query: string): void {
  const head = el("div", "sc-head", heading);
  const google = el("button", "sc-google", "Google ↗"); // the same words on Google
  google.onclick = (e) => { e.stopPropagation(); open({ title: "", line: "", image: "", url: `https://www.google.com/search?q=${encodeURIComponent(query)}` }); };
  head.append(google);
  box.replaceChildren(head, ...cards.map((card, i) => {
    const row = el("button", "sc-row");
    const pic = card.image ? Object.assign(el("img", "sc-pic"), { src: card.image }) : el("span", "sc-pic");
    const words = el("span", "sc-words");
    words.append(el("b", "", card.title), el("small", "", card.line));
    row.append(el("i", "", String(i + 1)), pic, words);
    row.onclick = (e) => { e.stopPropagation(); open(card); };
    return row;
  }));
}

// search_cards: show the card at once ("Searching"), then fill it.
registerEngineAction("search_cards", async (args) => {
  const query = str(args, "query"), kind = str(args, "kind") || "web";
  if (!query) return { ok: false, text: "There was nothing to search for." };
  cards = []; draw(`Searching “${query}”…`, query); showActivity("search-cards");
  try {
    cards = await invoke<Card[]>("search_cards", { kind, query });
    draw(query, query); showActivity("search-cards"); // new size, timer starts again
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
  open(card);
  return { ok: true, text: `Opened ${card.title}.` };
});