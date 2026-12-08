// How long we watch the frames after a click, in milliseconds. The movement takes about 600 ms, so 800 ms catches all of it.
const WATCH_MS = 800;

// Developer tool: after every click on the trigger box, count the screen frames for a short time and write the result into the output box.
export function initFpsMeter(trigger: HTMLElement, out: HTMLElement): void {
  // A counter of measurements. If you click again while one is still running, only the newest one is allowed to write its result.
  let latestRun = 0;
  // Do this on every click on the trigger.
  trigger.addEventListener("click", () => {
    // This is a new measurement: give it the next number.
    const run = ++latestRun;
    // The times (in ms) at which the browser drew a frame. We fill the list below.
    const stamps: number[] = [];
    // Called by the browser before every frame, and it tells us the time of that frame.
    const tick = (now: number): void => {
      // Another click started a newer measurement, so this one stops without writing anything.
      if (run !== latestRun) return;
      // Remember this frame's time.
      stamps.push(now);
      // Keep watching until we have watched long enough (time since the first frame we saw).
      if (now - stamps[0] < WATCH_MS) {
        // Ask for the next frame.
        requestAnimationFrame(tick);
        // Stop here, the result comes later.
        return;
      }
      // The time between each frame and the one before it, in milliseconds.
      const gaps = stamps.slice(1).map((time, i) => time - stamps[i]);
      // The whole watched time in seconds.
      const seconds = (stamps[stamps.length - 1] - stamps[0]) / 1000;
      // Frames per second = how many gaps we saw divided by the seconds they took.
      const fps = gaps.length / seconds;
      // The longest gap: if it is much bigger than the others, the movement stuttered there.
      const worst = Math.max(...gaps);
      // Show the result, rounded: for example "144 fps, longest gap 7.1 ms".
      out.textContent = `${Math.round(fps)} fps, longest gap ${worst.toFixed(1)} ms (${gaps.length} frames in ${Math.round(seconds * 1000)} ms)`;
    };
    // Ask for the first frame to start the measurement.
    requestAnimationFrame(tick);
  });
}
