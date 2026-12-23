// settingsStage.ts: the LIVE STAGE on top of the settings pages: your real island on a small screen, with buttons to play what this page is about.

type Island = Window & { islandScenes?: (page: string) => string[]; islandPlay?: (page: string, index: number) => void }; // what previewBoot.ts offers

const stage = document.createElement("div"); // built once, so the island never restarts
stage.id = "stage";
stage.innerHTML = '<div class="screen"><iframe src="/index.html?preview" title="Live preview of your island" tabindex="-1"></iframe></div><div class="chips"></div>';
const screen = stage.querySelector<HTMLElement>(".screen")!;
const frame = stage.querySelector("iframe")!;
const chips = stage.querySelector<HTMLElement>(".chips")!;
frame.style.pointerEvents = "none"; // the preview is only for looking: no click or hover reaches the island
new ResizeObserver(() => (frame.style.transform = `scale(${screen.clientWidth / 720})`)).observe(screen); // the island keeps its true proportions

let page = ""; // the page shown
let tour: number | undefined; // plays the scenes one after another until you pick one

function play(index: number): void {
  (frame.contentWindow as Island).islandPlay?.(page, index);
  [...chips.children].forEach((chip, i) => chip.classList.toggle("on", i === index));
}

function begin(): void { // fill the buttons and start the tour
  clearInterval(tour);
  const names = (frame.contentWindow as Island).islandScenes?.(page);
  if (!names) return void (tour = window.setTimeout(begin, 200)); // the island is still starting
  chips.replaceChildren(...names.map((name, i) => {
    const chip = document.createElement("button");
    chip.type = "button";
    chip.textContent = name;
    chip.addEventListener("click", () => { clearInterval(tour); play(i); });
    return chip;
  }));
  let at = 0;
  play(0);
  if (names.length > 1) tour = window.setInterval(() => play((at = (at + 1) % names.length)), 3800);
}

export function showStage(before: HTMLElement, next: string): void { // called on every redraw of a page
  if (!stage.isConnected) before.before(stage);
  stage.hidden = !next;
  if (next === page) return;
  page = next;
  if (page) begin();
  else clearInterval(tour);
}
