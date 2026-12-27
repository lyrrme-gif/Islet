// shapes.ts: the white shape that becomes glass behind a widget.
// A rounded glass card filling the window, 10 from each side.
export function card(c: CanvasRenderingContext2D): void {
  c.beginPath(); c.roundRect(10, 10, innerWidth - 20, innerHeight - 20, 28); c.fill(); // the shape
}
