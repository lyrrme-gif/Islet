// paint.ts: the COLOUR THEMES. A colour theme is the solid island (like Black) with a drawn scene instead of black. This file draws the scenes and the falling petals / snow; paint.css picks the colours and moves them.

// The names of the colour themes (the same words as in settings.ts and paint.css).
export const PAINTS = ["sunset", "meadow", "blossom", "ocean", "aurora", "midnight", "snow"];

// A soft round light: full colour in the middle, nothing at the edge.
const glow = (id: string, colour: string) => `<radialGradient id="${id}"><stop offset="0" style="stop-color:${colour};stop-opacity:.95"/><stop offset="1" style="stop-color:${colour};stop-opacity:0"/></radialGradient>`;
// A filled circle (x, y, size), with any extra words such as a fill or see-through strength.
const dot = (x: number, y: number, r: number, extra: string) => `<circle cx="${x}" cy="${y}" r="${r}" ${extra}/>`;
// Put a drawing at a place, with a size and a turn.
const put = (name: string, x: number, y: number, size: number, turn = 0, alpha = 1) => `<use href="#${name}" transform="translate(${x} ${y}) rotate(${turn}) scale(${size})" opacity="${alpha}"/>`;

// The small drawings that the scenes repeat: a five petal flower, a leaf and a little pine tree.
const petals = [0, 72, 144, 216, 288].map((a) => `<path transform="rotate(${a})" d="M0 0C-9-4-11-16-4-20L0-17 4-20C11-16 9-4 0 0Z"/>`).join("");
const SHAPES = `<g id="pt-flower"><g fill="url(#pt-petal)">${petals}</g>${dot(0, 0, 3.4, 'fill="#d6336c"')}${[20, 92, 164, 236, 308].map((a) => `<circle transform="rotate(${a})" cy="-6" r="1.1" fill="#ffd35c"/>`).join("")}</g>
<g id="pt-leaf"><path d="M0 0C14-18 44-22 66 0 44 22 14 18 0 0Z"/><path d="M2 0Q34-3 62 0M20-1l12-9M20-1l12 9M36-1l11-8M36-1l11 8" fill="none" stroke="#d9ffe4" stroke-opacity=".35" stroke-width=".9"/></g>
<path id="pt-pine" d="M0-30 9-14H5l9 13H8l10 14H-18l10-14h-6l9-13h-4z"/>`;

// BLOSSOM: two branches from the top corners, flowers on them, and soft far flowers behind.
const branch = (d: string, w: number) => `<path d="${d}" fill="none" stroke="#6b2a3f" stroke-width="${w}" stroke-linecap="round" opacity=".85"/>`;
const flowers: number[][] = [[18, 34, .95, 10], [46, 52, .7, 40], [78, 40, .55, -15], [104, 66, .42, 20], [12, 74, .6, -30], [446, 40, 1.05, -20], [410, 30, .65, 25], [384, 56, .8, 5], [438, 92, .55, 50], [360, 36, .4, 0], [34, 212, 1.15, 15], [70, 232, .7, -20], [8, 180, .6, 35], [424, 214, 1.2, -10], [390, 236, .75, 30], [456, 176, .65, 0]];
const BLOSSOM = `${dot(230, 250, 130, 'fill="url(#pt-b)" opacity=".8"')}
${put("pt-flower", 150, 190, 2.6, 12, .16)}${put("pt-flower", 318, 80, 2.2, -25, .14)}${put("pt-flower", 260, 226, 1.5, 40, .2)}
${branch("M-8 18C30 30 55 58 122 68", 5)}${branch("M40 44C50 62 30 70 10 82", 3)}${branch("M62 54C70 42 76 40 92 32", 2.5)}
${branch("M470 22C430 40 405 30 352 34", 5)}${branch("M420 34C405 52 392 52 376 62", 3)}${branch("M448 34C450 60 440 70 434 100", 2.5)}
${flowers.map(([x, y, s, a]) => put("pt-flower", x, y, s, a)).join("")}`;

// MEADOW: big leaves leaning in from every side, darker ones behind lighter ones.
const leaves: [number, number, number, number, string][] = [[-20, 40, 2.6, 25, "#0a4f2b"], [480, 20, 2.8, 150, "#0b5a30"], [-10, 250, 2.9, -40, "#0c5e33"], [470, 240, 2.6, 215, "#0a4a29"], [120, -30, 1.9, 70, "#1b8a4b"], [330, -36, 2.1, 115, "#167c43"], [-14, 110, 1.8, -8, "#2fae64"], [478, 128, 1.9, 188, "#239958"], [40, 262, 2, -68, "#3cbc70"], [412, 258, 2.1, 245, "#31ab64"], [6, -6, 1.3, 38, "#62d38a"], [462, -4, 1.4, 138, "#54c87f"], [180, 262, 1.6, -96, "#1d8c4e"]];
const MEADOW = `${dot(250, 90, 150, 'fill="url(#pt-b)" opacity=".55"')}${leaves.map(([x, y, s, a, c]) => `<g fill="${c}">${put("pt-leaf", x, y, s, a)}</g>`).join("")}`;

// SUNSET: a big soft sun sitting low, with two dunes in front of it.
const SUNSET = `${dot(230, 222, 150, 'fill="url(#pt-b)"')}${dot(230, 226, 74, 'fill="#ffc266" opacity=".75"')}${dot(230, 226, 52, 'fill="#ffe0a3" opacity=".85"')}
<path d="M0 196C70 168 140 200 220 214S390 190 460 172V234H0Z" fill="#b53a05" opacity=".8"/><path d="M0 216C90 232 190 206 290 218S410 236 460 214V234H0Z" fill="#7d2204" opacity=".85"/>`;

// OCEAN: a few layers of waves and some bubbles.
const wave = (y: number, c: string) => `<path d="M0 ${y}C50 ${y - 22} 105 ${y + 16} 170 ${y - 4}S300 ${y - 20} 360 ${y}S430 ${y + 8} 460 ${y - 12}V234H0Z" fill="${c}"/>`;
const OCEAN = `${dot(390, 10, 120, 'fill="url(#pt-b)" opacity=".8"')}${wave(150, "#2a93ea80")}${wave(182, "#0c62c8c0")}${wave(212, "#063f98")}
${[[34, 60, 5], [52, 38, 2.5], [430, 120, 6], [414, 96, 3], [22, 140, 3]].map(([x, y, r]) => dot(x, y, r, 'fill="none" stroke="#bfeaff" stroke-width="1" opacity=".6"')).join("")}`;

// A sprinkle of stars for the two night scenes.
const stars = [[20, 24], [58, 66], [96, 18], [141, 48], [188, 14], [232, 60], [279, 26], [322, 70], [368, 20], [405, 54], [441, 30], [34, 126], [120, 104], [350, 118], [430, 140], [210, 96]].map(([x, y], i) => dot(x, y, i % 3 ? .9 : 1.6, 'fill="#fff" opacity=".85"')).join("");

// AURORA: stars, curtains of light and black hills.
const curtain = (d: string, c: string, w: number) => [3, 2, 1].map((k) => `<path d="${d}" fill="none" stroke="${c}" stroke-width="${w * k}" stroke-linecap="round" opacity=".16"/>`).join(""); // three strokes on each other make a soft edge
const AURORA = `${stars}${curtain("M-20 170C90 40 170 150 260 80S400 30 490 70", "#25e0b8", 22)}${curtain("M-20 120C80 150 190 30 290 120S420 150 490 110", "#b44ae8", 18)}
<path d="M0 206 60 180 112 204 190 172 262 208 330 184 396 206 460 178V234H0Z" fill="#090d2a"/>`;

// MIDNIGHT: stars, a crescent moon and quiet hills.
const MIDNIGHT = `${stars}${dot(404, 62, 62, 'fill="url(#pt-b)" opacity=".7"')}<path d="M410 40a22 22 0 1 0 16 36 18 18 0 0 1-16-36Z" fill="#fdf1c8"/>
<path d="M0 198C80 160 150 208 240 196S390 164 460 190V234H0Z" fill="#111a3c"/><path d="M0 218C100 196 190 232 300 214S420 204 460 216V234H0Z" fill="#070b1c"/>`;

// SNOW: pale sky, two snow hills and little pine trees.
const pines = [[30, 196, 1.15], [56, 208, .8], [84, 214, .55], [430, 194, 1.25], [402, 210, .75], [452, 214, .7]];
const SNOW = `${dot(90, 30, 110, 'fill="url(#pt-b)"')}<path d="M0 182C90 150 170 196 260 190S390 156 460 176V234H0Z" fill="#cfddf2"/>
<g fill="#7f9bc4">${pines.map(([x, y, s]) => put("pt-pine", x, y, s)).join("")}</g><path d="M0 214C80 194 180 224 290 212S400 204 460 214V234H0Z" fill="#fff"/>`;

const SCENES: Record<string, string> = { sunset: SUNSET, meadow: MEADOW, blossom: BLOSSOM, ocean: OCEAN, aurora: AURORA, midnight: MIDNIGHT, snow: SNOW }; // theme name -> its drawing

// The painting that fills the island's shape: the two colour wash, then the scene. "slice" keeps the drawing's proportions and cuts what sticks out.
const PAINTING = `<defs>
<linearGradient id="paint-base" x1="0" y1="0" x2="1" y2="1"><stop offset="0" style="stop-color:var(--p1)"/><stop offset="1" style="stop-color:var(--p2)"/></linearGradient>
${glow("pt-b", "var(--p3)")}<radialGradient id="pt-petal" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="20"><stop offset="0" stop-color="#ff8fb4"/><stop offset=".6" stop-color="#ffd3e1"/><stop offset="1" stop-color="#fff3f7"/></radialGradient>${SHAPES}
<pattern id="island-paint" width="1" height="1" viewBox="0 0 460 234" preserveAspectRatio="xMidYMid slice"><rect width="460" height="234" fill="url(#paint-base)"/><g id="paint-scene"></g></pattern></defs>`;

// The falling pieces: 18 of them, spread over the width, each with its own speed, start and size.
const FALL = Array.from({ length: 18 }, (_, i) => `<span style="left:${(i * 37 + 5) % 100}%;--d:${7 + (i * 5) % 7}s;--w:-${(i * 2.3) % 13}s;--s:${0.6 + ((i * 3) % 5) / 8}"><i></i></span>`).join("");

// main.ts calls this once: put the painting into the page and the falling layer into the island (behind its content).
export function initPaint(): void {
  // In its own hidden picture: inside #notch-shape, notch.ts would take a drawing's path for the island's outline.
  document.body.insertAdjacentHTML("beforeend", `<svg width="0" height="0" style="position:absolute" aria-hidden="true">${PAINTING}</svg>`);
  document.querySelector("#notch")?.insertAdjacentHTML("afterbegin", `<div id="paint-fall" aria-hidden="true">${FALL}</div>`);
}

// ---- The painting as a canvas picture, for the water edge (glass/blackSwell.ts), which draws beside the island and cannot use the SVG fill. ----
const MARGIN = 24; // how far the picture reaches past the island's shape: more than the water ever swells
let sceneImage: HTMLImageElement | null = null; // the current theme's painting as a picture
let sceneName = ""; // which theme that picture shows
let skin: HTMLCanvasElement | null = null; // the painting at the island's size, with its edge colours carried outward
let skinKey = ""; // the theme and size the canvas was made for

// Turn the painting (wash and scene) into a picture. The colour names are replaced by their real values, because a picture cannot read the page's CSS.
function loadScene(name: string): void {
  sceneName = name; // remember which one is being made
  sceneImage = null; // the old one is wrong now
  const style = getComputedStyle(document.documentElement); // holds --p1 to --p4
  const defs = document.querySelector("#paint-base")?.parentElement?.innerHTML.replace(/<pattern[\s\S]*<\/pattern>/, "") ?? ""; // the gradients and small drawings
  const text = `<svg xmlns="http://www.w3.org/2000/svg" width="920" height="468" viewBox="0 0 460 234"><defs>${defs}</defs><rect width="460" height="234" fill="url(#paint-base)"/>${SCENES[name] ?? ""}</svg>`
    .replace(/var\((--p\d)\)/g, (_, word: string) => style.getPropertyValue(word).trim()); // the real colours
  const image = new Image(); // the picture
  image.onload = () => { if (sceneName === name) sceneImage = image; }; // usable once loaded
  image.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(text); // made from the text above
}

// The painting around the island's shape, as a fill for a canvas (null = not a colour theme, or the picture is not ready yet).
export function paintFill(pen: CanvasRenderingContext2D): CanvasPattern | null {
  const name = document.documentElement.dataset.paint ?? ""; // the colour theme now
  const box = document.querySelector("#notch-shape path")?.getBoundingClientRect(); // the painted shape
  if (!name || !box || box.width < 1 || box.height < 1) return null; // nothing to copy
  if (name !== sceneName) loadScene(name); // another theme: make its picture
  if (!sceneImage) return null; // still loading
  const dpr = window.devicePixelRatio || 1; // screen pixel density
  const w = Math.round(box.width * dpr); // the shape's width in real pixels
  const h = Math.round(box.height * dpr); // and height
  const m = Math.round(MARGIN * dpr); // the margin in real pixels
  if (skinKey !== `${name} ${w} ${h}`) { // another theme or size: make the canvas again
    skinKey = `${name} ${w} ${h}`;
    const core = document.createElement("canvas"); // exactly what the island shows
    core.width = w;
    core.height = h;
    const scale = Math.max(w / 920, h / 468); // fill the shape and cut what sticks out, like "slice"
    core.getContext("2d")!.drawImage(sceneImage, (w - 920 * scale) / 2, (h - 468 * scale) / 2, 920 * scale, 468 * scale);
    skin = document.createElement("canvas"); // the same with a margin all round
    skin.width = w + 2 * m;
    skin.height = h + 2 * m;
    const out = skin.getContext("2d")!;
    // Nine pieces: the middle as it is, and the outermost row, column or corner pixel stretched into the margin, so no seam shows at the edge.
    const across: [number, number, number, number][] = [[0, 1, 0, m], [0, w, m, w], [w - 1, 1, m + w, m]]; // from x, from width, to x, to width
    const down: [number, number, number, number][] = [[0, 1, 0, m], [0, h, m, h], [h - 1, 1, m + h, m]]; // the same downwards
    for (const [sx, sw, x, dw] of across) for (const [sy, sh, y, dh] of down) out.drawImage(core, sx, sy, sw, sh, x, y, dw, dh);
  }
  const fill = pen.createPattern(skin!, "no-repeat"); // the canvas as a fill
  fill?.setTransform(new DOMMatrix([1 / dpr, 0, 0, 1 / dpr, box.left - MARGIN, box.top - MARGIN])); // laid exactly over the island
  return fill;
}

// A small picture of one theme's painting, for the theme tiles in Settings. The ids get the theme's name added, so many pictures can share one page. The colours come from the element it is put in (paint.css).
export function scenePreview(name: string): string {
  const defs = `${glow("pt-b", "var(--p3)")}<radialGradient id="pt-petal" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="20"><stop offset="0" stop-color="#ff8fb4"/><stop offset=".6" stop-color="#ffd3e1"/><stop offset="1" stop-color="#fff3f7"/></radialGradient>${SHAPES}<linearGradient id="paint-base" x1="0" y1="0" x2="1" y2="1"><stop offset="0" style="stop-color:var(--p1)"/><stop offset="1" style="stop-color:var(--p2)"/></linearGradient>`;
  const svg = `<svg viewBox="0 0 460 234" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><defs>${defs}</defs><rect width="460" height="234" fill="url(#paint-base)"/>${SCENES[name] ?? ""}</svg>`;
  return svg.replace(/(pt-[a-z]+|paint-base)/g, `$1-${name}`); // own ids
}

// main.ts calls this when the theme changes: draw that theme's scene ("" = no colour theme, draw nothing).
export function showScene(name: string): void {
  const scene = document.querySelector("#paint-scene");
  if (scene) scene.innerHTML = SCENES[name] ?? "";
}
