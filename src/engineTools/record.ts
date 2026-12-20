// record.ts (engine tools): RECORDING BY VOICE (task 139, P7). One tool, record_control: start, stop, pause, resume or ask how it is going. It drives OBS Studio through the same store as the Record tab (tabs/recordStore.ts), so the tab, the Home widget and the REC pill all show what the voice did. The OBS connection is normally only open while a screen looks at it, so this tool opens it for a short while and lets go again. If OBS is not running, "start" opens OBS and starts the recording as soon as OBS answers. The row is in enginepage.rs (that file also gives this tool a longer waiting time).

// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// The recording store: the connection, the state and the things that change it.
import { holdObs, recState, recSeconds, syncRecStatus, toggleRecord, launchAndRecord, togglePause } from "../tabs/recordStore";
// Reading the model's arguments.
import { str } from "./args";

// How long we wait for OBS to answer an already running connection, in milliseconds.
const CONNECT_WAIT_MS = 5000;
// How long we wait for OBS to start when it was off, in milliseconds (the engine waits a bit longer than this for our answer).
const LAUNCH_WAIT_MS = 15000;
// How long we keep the connection open after a normal command, in milliseconds.
const HOLD_MS = 8000;
// How long we keep it open while OBS is starting (the store waits up to 60 seconds for it).
const HOLD_LAUNCH_MS = 70000;

// The timer that lets go of the connection again.
let releaseTimer: number | undefined;

// Keep the OBS connection open for a while (a new call moves the end further away).
function holdFor(ms: number): void {
  // Ask the store to open the connection (does nothing when it is already open).
  holdObs("engine", true);
  // Forget the old end time, set a new one.
  if (releaseTimer !== undefined) window.clearTimeout(releaseTimer);
  releaseTimer = window.setTimeout(() => {
    releaseTimer = undefined;
    // Let go. (If the Record tab or the REC pill needs OBS, they keep it open on their own.)
    holdObs("engine", false);
  }, ms);
}

// Wait a number of milliseconds.
function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

// Seconds as a clock: "2:15" or "1:02:15".
function clock(seconds: number): string {
  // Whole seconds, split into hours, minutes, seconds.
  const total = Math.max(0, Math.floor(seconds));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  // Seconds always have two digits; minutes too when there are hours.
  const ss = String(s).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

// Open the connection and wait until OBS answers. Gives back "ready", "offline" (OBS is not running), or a sentence about what is wrong (for example a missing password).
async function connect(): Promise<string> {
  // Open it (or keep it open).
  holdFor(HOLD_MS);
  // While the link is still being made, wait a little at a time.
  const started = performance.now();
  while (recState().link === "connecting" && performance.now() - started < CONNECT_WAIT_MS) await sleep(100);
  const link = recState().link;
  // Connected: read how the recording is right now, so we never act on old news.
  if (link === "ready") {
    await syncRecStatus();
    return "ready";
  }
  // OBS wants a password we do not have.
  if (link === "password") return "OBS needs its password: add it in the settings.";
  // OBS is not running (or did not answer in time).
  return "offline";
}

// record_control: start, stop, pause, resume or status.
registerEngineAction("record_control", async (args) => {
  // What to do.
  const action = str(args, "action");
  // The answer when something goes wrong: no chip, the model says it.
  const fail = (text: string) => ({ ok: false, text });

  // Start with OBS off: open OBS and record as soon as it answers.
  const linked = await connect();
  if (linked !== "ready" && linked !== "offline") return fail(linked);
  if (linked === "offline") {
    // Only "start" may open OBS; the others need a running OBS.
    if (action !== "start") return fail(action === "status" ? "OBS is not running, so nothing is recording." : "OBS is not running.");
    // Keep the connection open long enough for OBS to start.
    holdFor(HOLD_LAUNCH_MS);
    // The store opens OBS, waits for it and then records. We wait only a while for it; it carries on by itself.
    const launching = launchAndRecord();
    const early = await Promise.race([launching, sleep(LAUNCH_WAIT_MS).then(() => "later")]);
    // OBS was slow: the recording will start by itself.
    if (early === "later") return { ok: true, text: "OBS is starting; the recording starts as soon as it is ready.", chip: { text: "Starting OBS", icon: "record", tone: "info" as const } };
    // OBS refused or did not answer.
    if (early) return fail(early);
    return { ok: true, text: "OBS started and the recording is running.", chip: { text: "Recording", icon: "record", tone: "bad" as const } };
  }

  // OBS is connected: the state is fresh.
  const now = recState();
  const time = clock(recSeconds());

  // status: how is it going?
  if (action === "status") {
    if (!now.recording) return { ok: true, text: "Not recording.", chip: { text: "Not recording", icon: "record", tone: "info" as const } };
    if (now.paused) return { ok: true, text: `Recording is paused at ${time}.`, chip: { text: `Paused ${time}`, icon: "record", tone: "info" as const } };
    return { ok: true, text: `Recording for ${time}.`, chip: { text: `Recording ${time}`, icon: "record", tone: "bad" as const } };
  }

  // start
  if (action === "start") {
    if (now.recording) return { ok: true, text: `Already recording (${time}).`, chip: { text: `Recording ${time}`, icon: "record", tone: "bad" as const } };
    const problem = await toggleRecord();
    return problem ? fail(problem) : { ok: true, text: "Recording started.", chip: { text: "Recording", icon: "record", tone: "bad" as const } };
  }

  // stop
  if (action === "stop") {
    if (!now.recording) return fail("Nothing is recording.");
    const problem = await toggleRecord();
    return problem ? fail(problem) : { ok: true, text: `Recording stopped after ${time}; OBS is saving the file.`, chip: { text: `Saved ${time}`, icon: "record", tone: "good" as const } };
  }

  // pause and resume
  if (action === "pause" || action === "resume") {
    if (!now.recording) return fail("Nothing is recording.");
    // Already in the asked state.
    if (action === "pause" && now.paused) return { ok: true, text: "It is already paused.", chip: { text: `Paused ${time}`, icon: "record", tone: "info" as const } };
    if (action === "resume" && !now.paused) return { ok: true, text: "It is already running.", chip: { text: `Recording ${time}`, icon: "record", tone: "bad" as const } };
    const problem = await togglePause();
    if (problem) return fail(problem);
    return action === "pause"
      ? { ok: true, text: `Recording paused at ${time}.`, chip: { text: `Paused ${time}`, icon: "record", tone: "info" as const } }
      : { ok: true, text: "Recording resumed.", chip: { text: "Recording", icon: "record", tone: "bad" as const } };
  }

  // Anything else.
  return fail("I can start, stop, pause, resume or check the recording.");
});
