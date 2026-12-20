// pillWash.ts: the album colour on the music pill. It is painted on a canvas cut to the island's REAL outline, including the water edge, so the colour swells with the pill toward the cursor.
import { glassSwell } from "../glass/glass";
import { swollenOutline } from "../glass/blackSwell";

export function initPillWash(box: HTMLElement): void {
  const canvas = document.createElement("canvas");
  canvas.className = "mu-wash";
  document.getElementById("notch")!.prepend(canvas); // on the island itself, so it has the island's size also while it glides
  const ctx = canvas.getContext("2d")!;
  let last = ""; // what was painted last: nothing changed = nothing to do

  function frame(): void {
    requestAnimationFrame(frame);
    const island = document.getElementById("notch");
    if (!island || !box.classList.contains("on")) return;
    const a = box.style.getPropertyValue("--mu-a"), b = box.style.getPropertyValue("--mu-b");
    if (!a || !b) return; // the cover is not measured yet
    const cr = canvas.getBoundingClientRect(), nr = island.getBoundingClientRect();
    const swell = glassSwell();
    const dpr = window.devicePixelRatio || 1;
    const key = [a, b, dpr, cr.left, cr.top, cr.width, cr.height, nr.left, nr.top, nr.width, nr.height, swell?.x, swell?.y, swell?.k].join();
    if (key === last || cr.width < 1) return;
    last = key;
    canvas.width = Math.round(cr.width * dpr);
    canvas.height = Math.round(cr.height * dpr);
    // The shape: the island's outline, plus the swollen one while the water edge moves.
    ctx.setTransform(dpr, 0, 0, dpr, -cr.left * dpr, -cr.top * dpr); // window pixels
    ctx.fillStyle = "#000";
    ctx.fill(swollenOutline(island, swell ?? { x: 0, y: 0, k: 0 }));
    // The colour, only where the shape is.
    ctx.globalCompositeOperation = "source-in";
    const g = ctx.createLinearGradient(nr.left, 0, nr.right, 0);
    const see = (c: string, alpha: number) => c.replace("rgb(", "rgba(").replace(")", `,${alpha})`);
    g.addColorStop(0, see(a, 0.38));
    g.addColorStop(0.5, see(a, 0.14));
    g.addColorStop(1, see(b, 0.32));
    ctx.fillStyle = g;
    ctx.fillRect(cr.left, cr.top, cr.width, cr.height);
    ctx.globalCompositeOperation = "source-over";
  }
  requestAnimationFrame(frame);
}