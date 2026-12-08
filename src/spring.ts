// The two numbers that decide how the spring feels.
export type SpringOptions = {
  // How hard the spring pulls toward the target. Higher = faster and snappier.
  stiffness: number;
  // The friction that slows the movement down. Higher = less bounce, lower = more wobble.
  damping: number;
};

// What createSpring gives back: the two buttons we can press on the spring.
export type Spring = {
  // "Go to this number": the spring starts moving toward it from wherever it is now, keeping its current speed.
  setTarget: (target: number) => void;
  // "Be at this number right now": stops all movement and puts the spring there instantly (no animation).
  jumpTo: (value: number) => void;
};

// When is the spring "finished"? These two limits are written for PIXELS (the island moves sizes in pixels).
// Closer to the target than this many pixels counts as arrived: 0.01 px is far too small to see.
const REST_DISTANCE = 0.01;
// Slower than this many pixels per second counts as stopped.
const REST_SPEED = 0.1;

// Build a spring. It moves ONE number (for example a width in pixels) and calls onUpdate with the new number on every screen frame.
export function createSpring(options: SpringOptions, onUpdate: (value: number) => void, initial: number): Spring {
  // Where the number is right now.
  let value = initial;
  // How fast the number is moving right now (units per second). Positive = going up.
  let velocity = 0;
  // Where the number wants to go.
  let target = initial;
  // The id of the frame we asked the browser for. 0 means "no frame requested, the spring is resting".
  let frameId = 0;
  // The time of the previous frame, in milliseconds, so we know how much time passed.
  let lastTime = 0;

  // The physics for one screen frame. The browser calls this by itself, once per frame, and tells us the time (now).
  const step = (now: number): void => {
    // How many seconds passed since the last frame. We cap it at 1/30 s so one slow frame (a lag spike) cannot make the spring explode.
    const frameSeconds = Math.min((now - lastTime) / 1000, 1 / 30);
    // Remember this frame's time for the next one.
    lastTime = now;
    // Cut the frame into small slices of at most 1/240 s: small slices make the physics accurate and stable.
    const slices = Math.max(1, Math.ceil(frameSeconds * 240));
    // The length of one slice, in seconds.
    const dt = frameSeconds / slices;
    // Repeat the physics once per slice.
    for (let i = 0; i < slices; i++) {
      // The spring pulls back toward the target (the farther away, the stronger), and friction pushes against the current speed. This is the acceleration.
      const acceleration = -options.stiffness * (value - target) - options.damping * velocity;
      // Acceleration changes the speed a little.
      velocity += acceleration * dt;
      // Speed changes the position a little.
      value += velocity * dt;
    }
    // Tell the island the new number so it can redraw itself.
    onUpdate(value);
    // If we are almost exactly at the target AND almost not moving, the spring is finished.
    if (Math.abs(value - target) < REST_DISTANCE && Math.abs(velocity) < REST_SPEED) {
      // Snap exactly onto the target so no tiny error is left behind.
      value = target;
      // Stop the movement completely.
      velocity = 0;
      // Draw the final exact position once.
      onUpdate(value);
      // Mark the spring as resting (no frame requested).
      frameId = 0;
      // Stop here: no more frames until someone sets a new target.
      return;
    }
    // Not finished yet: ask the browser to call step again on the next frame.
    frameId = requestAnimationFrame(step);
  };

  // Hand the two buttons back to whoever built the spring.
  return {
    // Button 1: move toward a new target.
    setTarget(newTarget: number): void {
      // Remember the new target. Position and velocity stay as they are, so a click in the middle of a movement turns smoothly around.
      target = newTarget;
      // If the spring is resting, wake it up.
      if (frameId === 0) {
        // Start the clock now, so the first frame does not see a huge time gap.
        lastTime = performance.now();
        // Ask the browser for the first frame.
        frameId = requestAnimationFrame(step);
      }
    },
    // Button 2: teleport to a value and stay there.
    jumpTo(newValue: number): void {
      // If a frame is waiting, cancel it so the spring stops moving.
      if (frameId !== 0) cancelAnimationFrame(frameId);
      // Mark the spring as resting.
      frameId = 0;
      // Put the number there.
      value = newValue;
      // That is also the target now.
      target = newValue;
      // No movement.
      velocity = 0;
      // Redraw once at the new place.
      onUpdate(value);
    },
  };
}
