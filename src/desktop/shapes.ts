// shapes.ts: the glass widgets. Each one says which shapes are glass ("paint") and which words go on top ("html").
export type Glassy = { paint: (c: CanvasRenderingContext2D, now: Date) => void; html: (now: Date) => string };

// Tall rounded digits, 0 to 9, drawn as thick lines in a box 100 wide and 260 tall.
const DIGITS = [
  "M14 50A36 36 0 0 1 86 50V210A36 36 0 0 1 14 210Z", "M30 44L58 14V246", "M14 52C14 4 86 4 86 58C86 100 14 170 14 246H86",
  "M16 42C24 4 86 4 86 62C86 105 66 122 44 122C66 122 86 140 86 188C86 258 22 260 14 214", "M64 14L14 182H90M68 100V246",
  "M82 14H22L18 118C36 92 86 96 86 170V188C86 258 24 262 14 212", "M80 30C60 2 14 14 14 90V196C14 262 86 262 86 190C86 118 22 118 14 166",
  "M14 14H86L36 246", "M50 14C2 14 2 120 50 120C98 120 98 14 50 14ZM50 120C0 120 0 246 50 246C100 246 100 120 50 120Z",
  "M86 94C78 142 14 142 14 70C14-2 86-2 86 64V170C86 246 40 258 20 230",
];
// Draw some digits side by side, starting at (x, y), "k" times the box size.
function digits(c: CanvasRenderingContext2D, text: string, x: number, y: number, k: number): void {
  for (const d of text) { // one by one
    c.save(); c.translate(x, y); c.scale(k, k); c.lineWidth = 30; c.lineCap = c.lineJoin = "round"; // thick and soft
    c.stroke(new Path2D(DIGITS[+d])); c.restore(); // draw it
    x += 122 * k; // next place
  }
}
const two = (n: number) => String(n).padStart(2, "0"); // 7 -> "07"
const word = (now: Date, options: Intl.DateTimeFormatOptions) => now.toLocaleDateString("en-GB", options); // a date in words
// A rounded glass card filling the window, 10 from each side.
export function card(c: CanvasRenderingContext2D): void {
  c.beginPath(); c.roundRect(10, 10, innerWidth - 20, innerHeight - 20, 28); c.fill(); // the shape
}
// The days of this week, Monday first.
const week = (now: Date) => Array.from({ length: 7 }, (_, i) => new Date(now.getFullYear(), now.getMonth(), now.getDate() - ((now.getDay() + 6) % 7) + i));

export const GLASSY: Record<string, Glassy> = {
  // The lock screen look: the date over one row of tall digits.
  time: {
    paint: (c, now) => {
      digits(c, two(now.getHours()), 20, 60, 0.7); digits(c, two(now.getMinutes()), 232, 60, 0.7); // hours, minutes
      for (const y of [120, 184]) { c.beginPath(); c.arc(210, y, 11, 0, 7); c.fill(); } // the colon
    },
    html: (now) => `<h1>${word(now, { weekday: "long", day: "numeric", month: "long" })}</h1>`,
  },
  // Hours over minutes, very big.
  stack: { paint: (c, now) => { digits(c, two(now.getHours()), 28, 14, 0.74); digits(c, two(now.getMinutes()), 28, 214, 0.74); }, html: () => "" },
  // The month on a glass card.
  calendar: {
    paint: card,
    html: (now) => {
      const blank = (new Date(now.getFullYear(), now.getMonth(), 1).getDay() + 6) % 7; // empty cells before day 1
      const days = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate(); // days in this month
      const cells = [..."MTWTFSS"].map((d) => `<i>${d}</i>`).join("") + "<b></b>".repeat(blank) + Array.from({ length: days }, (_, i) => `<b class="${i + 1 === now.getDate() ? "today" : ""}">${i + 1}</b>`).join("");
      return `<h2>${word(now, { month: "long", year: "numeric" })}</h2><div class="month">${cells}</div>`;
    },
  },
  // Today's number, big.
  date: { paint: card, html: (now) => `<h2>${word(now, { weekday: "long" })}</h2><strong>${now.getDate()}</strong><h2>${word(now, { month: "long" })}</h2>` },
  // This week in one strip.
  week: { paint: card, html: (now) => `<div class="month">${week(now).map((d) => `<i>${word(d, { weekday: "short" })}</i>`).join("")}${week(now).map((d) => `<b class="${d.getDate() === now.getDate() ? "today" : ""}">${d.getDate()}</b>`).join("")}</div>` },
  // A round glass clock.
  orb: {
    paint: (c) => { c.beginPath(); c.arc(innerWidth / 2, innerHeight / 2, innerWidth / 2 - 10, 0, 7); c.fill(); }, // the disc
    html: (now) => { // the three hands and twelve marks
      const hand = (turn: number, length: number, wide: number) => `<line x1="0" y1="8" x2="0" y2="${-length}" stroke-width="${wide}" transform="rotate(${turn})"/>`;
      const marks = Array.from({ length: 12 }, (_, i) => `<line x1="0" y1="-84" x2="0" y2="-90" stroke-width="2" transform="rotate(${i * 30})"/>`).join("");
      return `<svg viewBox="-100 -100 200 200">${marks}${hand(now.getHours() * 30 + now.getMinutes() / 2, 46, 7)}${hand(now.getMinutes() * 6, 70, 5)}${hand(now.getSeconds() * 6, 76, 1.5)}</svg>`;
    },
  },
};
