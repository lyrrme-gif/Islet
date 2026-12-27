// film.ts: plays the live wallpaper's video hidden behind a widget's glass, in step with the wallpaper, so the glass moves as smoothly as the video.

type Clock = { time: number; at: number; playing: boolean; rate: number; fit: string; blur: number; dim: number; scene: boolean; app: boolean }; // what wallpaper.html tells
type Screen = { film(video: HTMLVideoElement, clock: Clock): void; unfilm(): void }; // the glass that shows the frames

// Paint the part of the wallpaper that starts at (left, top) screen dots onto a patch, the same way the wallpaper shows it.
export function drawWallpaper(patch: HTMLCanvasElement, video: HTMLVideoElement, look: Clock, left: number, top: number): void {
  const c = patch.getContext("2d")!; // the brush
  const sw = screen.width * devicePixelRatio, sh = screen.height * devicePixelRatio; // the screen the wallpaper fills
  const sx = sw / video.videoWidth, sy = sh / video.videoHeight; // how much the video is stretched each way
  const same = look.fit === "cover" ? Math.max(sx, sy) : Math.min(sx, sy); // fill the screen, or fit inside it
  const zoom = 1 + look.blur * 0.01; // the wallpaper grows a little when blurred
  const w = video.videoWidth * (look.fit === "fill" ? sx : same) * zoom, h = video.videoHeight * (look.fit === "fill" ? sy : same) * zoom; // the video's size on screen
  c.fillStyle = "#000"; c.fillRect(0, 0, patch.width, patch.height); // black bars where the video does not reach
  if (look.blur > 0) c.filter = `blur(${look.blur * devicePixelRatio}px)`; // the same blur as the wallpaper
  c.drawImage(video, (sw - w) / 2 - left, (sh - h) / 2 - top, w, h); // only the part behind us lands on the patch
  c.filter = "none"; c.fillStyle = `rgba(0,0,0,${look.dim})`; c.fillRect(0, 0, patch.width, patch.height); // the same dimming
}

export function makeFilm(glass: Screen) {
  const video = document.createElement("video"); // our own copy of the wallpaper video
  video.muted = true; video.loop = true; video.crossOrigin = "anonymous"; // silent, endless, and allowed to be drawn
  video.style.cssText = "position:fixed;left:0;top:0;width:1px;height:1px;opacity:0;pointer-events:none;"; // never seen, but the browser keeps giving frames
  document.body.appendChild(video); // it must be on the page
  let path = "", clock: Clock | null = null, broken = "", waiting = false; // which file, the latest news, the file that failed, frame asked for?
  const paint = () => { // copy the current frame into the glass
    if (!path || !clock || video.readyState < 2) return; // nothing to show yet
    try { glass.film(video, clock); } catch (e) { broken = path; glass.unfilm(); console.warn("film", e); } // cannot draw it: use pictures again
  };
  const next = () => { waiting = false; paint(); ask(); }; // a new frame arrived
  const ask = () => { if (!waiting && path && path !== broken) { waiting = true; video.requestVideoFrameCallback(next); } }; // wait for the next one
  const stop = () => { // back to pictures, and stop decoding
    if (path) { path = ""; video.removeAttribute("src"); video.load(); waiting = false; } // let the file go
    glass.unfilm(); // the glass may take pictures again
    return false; // not filming
  };
  return {
    stop,
    // Keep in step. Says false when the video cannot be used, so the caller takes pictures instead.
    follow(file: string, overApps = true): boolean {
      try { clock = JSON.parse(localStorage.getItem("islet-wallpaper-clock") ?? "null") as Clock | null; } catch { clock = null; } // the wallpaper's news
      if (!clock || Date.now() - clock.at > 3000 || clock.scene || (!overApps && clock.app) || file === broken) return stop(); // no news, music scene, or it failed
      if (file !== path) { path = file; waiting = false; video.src = "http://asset.localhost/" + encodeURIComponent(file); } // load the same file
      if (video.error) { broken = file; return stop(); } // it cannot be loaded: do not try this one again
      if (video.readyState < 2) return false; // still loading: pictures until then
      const target = (clock.time + (clock.playing ? ((Date.now() - clock.at) / 1000) * clock.rate : 0)) % video.duration; // where the wallpaper is now
      video.playbackRate = clock.rate; // the same speed
      if (!video.seeking && Math.abs(video.currentTime - target) > 0.15) video.currentTime = target; // drifted: jump there
      if (clock.playing && video.paused) void video.play().catch(() => {}); // play with it
      if (!clock.playing && !video.paused) video.pause(); // pause with it
      paint(); ask(); // show now (also while paused or after a move)
      return file !== broken; // filming
    },
  };
}
