// paint.ts: the COLOUR THEMES. A colour theme is the solid island (like Black) with a fixed painted background instead of black. This file adds the painting to the island's shape picture; paint.css picks the colours.

// The names of the colour themes (the same words as in settings.ts and paint.css).
export const PAINTS = ["sunset", "meadow", "blossom", "ocean", "aurora", "midnight", "snow"];

// The painting: a two colour wash, three soft pools of light and one wide soft wave. It stretches with the island (0 to 100 across and down).
const glow = (id: string, colour: string) => `<radialGradient id="${id}"><stop offset="0" style="stop-color:var(${colour});stop-opacity:.95"/><stop offset="1" style="stop-color:var(${colour});stop-opacity:0"/></radialGradient>`;
const PAINTING = `<defs>
<linearGradient id="paint-base" x1="0" y1="0" x2="1" y2="1"><stop offset="0" style="stop-color:var(--p1)"/><stop offset="1" style="stop-color:var(--p2)"/></linearGradient>
${glow("paint-a", "--p3")}${glow("paint-b", "--p4")}
<pattern id="island-paint" width="1" height="1" viewBox="0 0 100 100" preserveAspectRatio="none">
<rect width="100" height="100" fill="url(#paint-base)"/>
<ellipse cx="78" cy="8" rx="48" ry="70" fill="url(#paint-a)"/>
<ellipse cx="12" cy="95" rx="50" ry="65" fill="url(#paint-a)" opacity=".55"/>
<ellipse cx="42" cy="40" rx="38" ry="55" fill="url(#paint-b)" opacity=".6"/>
<ellipse cx="62" cy="96" rx="70" ry="30" transform="rotate(-14 62 96)" fill="url(#paint-b)" opacity=".8"/>
</pattern></defs>`;

// main.ts calls this once: put the painting inside the island's shape picture.
export function initPaint(): void {
  document.querySelector("#notch-shape")?.insertAdjacentHTML("afterbegin", PAINTING);
}
