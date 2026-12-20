// shazam.ts (engine tool): SHAZAM BY VOICE (task 139, P4). "What song is this?" starts a Shazam round (Rust shazam.rs: first the media session, then the PC's sound) and waits for its result, then hands the song back to the model as a sentence. The island itself already shows the round on the closed pill (popups/shazam.ts: bars, then the song chip), so this action adds no chip of its own. The row is in enginepage.rs (that file also gives this tool a longer waiting time).

// invoke = call a Rust command; listen = hear the events Rust pushes.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// The listening time setting (the same one the Home widget uses).
import { getSetting } from "../settingsStore";

// What Rust sends when a round ends (only the fields we need).
type Result = { ok: boolean; title: string; artist: string; message: string };

// The longest we wait for a round, in milliseconds (recording is up to 12 s, then the network).
const GIVE_UP_MS = 27_000;

// shazam_identify: find the song that plays on this PC.
registerEngineAction("shazam_identify", async () => {
  // How many seconds to listen: the Shazam setting, or 10.
  const value = Number(getSetting("shazamSeconds"));
  const seconds = Number.isFinite(value) && value > 0 ? value : 10;
  // Wait for the result event. It is set up BEFORE the round starts, so a fast answer is never missed.
  let stop: (() => void) | undefined;
  const answer = new Promise<Result | undefined>((resolve) => {
    const timer = window.setTimeout(() => resolve(undefined), GIVE_UP_MS);
    listen<Result>("shazam-result", (event) => {
      window.clearTimeout(timer);
      resolve(event.payload);
    }).then((off) => {
      stop = off;
    }).catch(() => resolve(undefined));
  });
  try {
    // Start the round (Rust ignores it when one already runs; then we simply get that round's result).
    await invoke("shazam_listen", { seconds });
    const result = await answer;
    // Nothing came back in time.
    if (!result) return { ok: false, text: "Shazam did not answer in time." };
    // Found: say which song.
    if (result.ok) return { ok: true, text: `The song is "${result.title}" by ${result.artist}.` };
    // Not found: say why, shortly.
    return { ok: false, text: result.message ? `I could not recognise the song: ${result.message}` : "I could not recognise the song." };
  } finally {
    // Stop listening to the event.
    stop?.();
  }
});
