// snap.ts: dragging a widget in edit mode. It follows the mouse and snaps into line with the other widgets and the middle of the screen; guide lines show what it lined up with.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { emit } from "@tauri-apps/api/event"; // messages to the other pages
import { currentMonitor, cursorPosition, getCurrentWindow, PhysicalPosition } from "@tauri-apps/api/window"; // this window and the screen
import { getSetting } from "../settingsStore"; // the snapping switch

const REACH = 10; // how close (page pixels) before it jumps into line
const insetKey = (kind: string) => `islet-desk-inset-${kind}`; // how far a card sits inside its window

// The best snap in one direction. "own" are the widget's lines measured from its corner, "targets" the lines to meet.
function snap(at: number, own: number[], targets: number[][], reach: number): { at: number; line: number | null } {
  let best = { at, line: null as number | null }, gap = reach + 1;
  own.forEach((offset, i) => { // left with left, middle with middle, right with right
    for (const line of targets[i]) if (Math.abs(line - (at + offset)) < gap) { gap = Math.abs(line - (at + offset)); best = { at: Math.round(line - offset), line }; }
  });
  return best;
}

export function dragWidget(card: HTMLElement, kind: string, shoot: () => void): void {
  const own = getCurrentWindow();
  localStorage.setItem(insetKey(kind), String(10 * devicePixelRatio)); // the others read it
  card.addEventListener("pointerdown", async (down) => {
    if (down.button !== 0 || !document.documentElement.classList.contains("edit") || (down.target as Element).closest("button, input, textarea, label")) return; // left button, edit mode, not a button
    card.setPointerCapture(down.pointerId); // keep hearing the mouse outside the window
    let held = true, busy = false;
    card.onpointerup = card.onpointercancel = () => { held = false; card.onpointermove = null; void emit("desk-guides", { x: null, y: null }); }; // let go: lines away
    shoot(); // one new picture per drag
    const inset = 10 * devicePixelRatio;
    localStorage.setItem(insetKey(kind), String(inset)); // the size may have changed since
    const from = await cursorPosition(), at = await own.outerPosition(), size = await own.outerSize(), screen_ = await currentMonitor(); // where it all began
    const others = await invoke<[string, number, number, number, number][]>("desk_others").catch(() => []); // the other widgets: kind, left, top, width, height
    const area = screen_?.workArea;
    // The wave may go down behind the taskbar (its flat edge stops at the screen's bottom); the others stop above it.
    const lowest = !screen_ ? Infinity : kind === "visualizer" ? screen_.position.y + screen_.size.height - Math.round(size.height * 0.7) : area!.position.y + area!.size.height - size.height;
    const lines = (start: number, length: number, edge: number) => [start + edge, start + length / 2, start + length - edge]; // first edge, middle, last edge
    const across: number[][] = [[], [], []], down_: number[][] = [[], [], []]; // lines to meet: left / middle / right and top / middle / bottom
    for (const [other, x, y, w, h] of others) {
      const edge = Number(localStorage.getItem(insetKey(other)) ?? inset);
      lines(x, w, edge).forEach((line, i) => across[i].push(line));
      lines(y, h, edge).forEach((line, i) => down_[i].push(line));
    }
    if (area) { across[1].push(area.position.x + area.size.width / 2); down_[1].push(area.position.y + area.size.height / 2); } // the middle of the screen
    card.onpointermove = async () => {
      if (busy || !held) return; // one move at a time
      busy = true;
      const now = await cursorPosition(), on = getSetting("deskSnap") === "on", reach = REACH * devicePixelRatio;
      let x = at.x + now.x - from.x, y = at.y + now.y - from.y; // follow the mouse
      const sx = snap(x, lines(0, size.width, inset), on ? across : [[], [], []], reach), sy = snap(y, lines(0, size.height, inset), on ? down_ : [[], [], []], reach);
      x = sx.at; y = Math.min(lowest, sy.at);
      await own.setPosition(new PhysicalPosition(Math.round(x), Math.round(y)));
      if (held) void emit("desk-guides", { x: sx.line, y: y === sy.at ? sy.line : null }); // show what it met
      busy = false;
    };
  });
}
