// stats.ts (engine tools): PC STATS AND SPEED TEST (task 145), shown on one card.

// Call Rust commands.
import { invoke } from "@tauri-apps/api/core";
// The island manager.
import { registerActivity, showActivity, endActivity } from "../activities";
// Register the tools.
import { registerEngineAction } from "../engineActions";
// The settings.
import { getSetting } from "../settingsStore";
// The views on the island.
import { viewsOn, showPc, showDisk, showBattery, showSpeed, closeSpeed, type Numbers } from "./views";
// Read the model's arguments.
import { str } from "./args";

// The running speed test (0 = none). A cancelled one sees another number and keeps quiet.
let job = 0;
let count = 0;

// The card: heading, lines, one button.
const box = document.createElement("div");
box.id = "stats-card";
const title = document.createElement("b");
const body = document.createElement("p");
const buttons = document.createElement("div");
const button = document.createElement("button");
button.type = "button";
buttons.append(button);
box.append(title, body, buttons);
registerActivity({ id: "stats-card", priority: 10, waits: true, answer: true, ms: 20000, element: box, size: () => ({ width: 340, height: 170 }) });

// Fill the card and show it. While a test runs it stays (null).
function show(head: string, text: string, running = false): void {
  title.textContent = head;
  body.textContent = text;
  button.textContent = running ? "Cancel" : "Close";
  button.onclick = (e) => {
    e.stopPropagation();
    if (running) cancel();
    else endActivity("stats-card");
  };
  showActivity("stats-card", running ? null : Number(getSetting("statsSeconds")) * 1000);
}

// Stop the test and take the card away.
function cancel(): void {
  job = 0;
  invoke("speed_stop").catch(() => {});
  endActivity("stats-card");
  // The voice card goes too.
  closeSpeed();
}

// Ping, download, upload: each result appears as soon as it is known.
async function run(mine: number): Promise<void> {
  const lines: string[] = [];
  const part = (name: string, size = 0) => invoke<number>("speed_part", { part: name, size });
  // The numbers for the voice card.
  const now: { ping: number | null; down: number | null; up: number | null; failed: string } = { ping: null, down: null, up: null, failed: "" };
  // With voice cards on, the glowing card shows the test; otherwise the plain one.
  const view = viewsOn();
  // Closing the running card stops the test.
  const halt = () => { if (job === mine) { job = 0; invoke("speed_stop").catch(() => {}); } };
  const step = (next: string) => (view ? showSpeed(now, halt) : show("Speed test", [...lines, next].join("\n"), true));
  try {
    step("Checking the ping...");
    const ping = await part("ping");
    if (job !== mine) return;
    now.ping = ping;
    lines.push(`Ping: ${Math.round(ping)} ms`);
    step("Downloading...");
    const down = await part("down");
    if (job !== mine) return;
    now.down = down;
    lines.push(`Download: ${down.toFixed(1)} Mbps`);
    step("Uploading...");
    // About two seconds of the download speed, so a slow line is not kept waiting.
    const up = await part("up", Math.round(down * 250000));
    if (job !== mine) return;
    now.up = up;
    // The same memory as the Speed widget, so it shows this result too.
    localStorage.setItem("islet.speedLast", JSON.stringify({ ping, down, up: up }));
    lines.push(`Upload: ${up.toFixed(1)} Mbps`);
    job = 0;
    if (view) showSpeed(now, null);
    else show("Speed test", lines.join("\n"));
  } catch (error) {
    if (job !== mine) return;
    job = 0;
    if (view) showSpeed({ ...now, failed: String(error) }, null);
    else show("Speed test failed", [...lines, String(error)].join("\n"));
  }
}

registerEngineAction("pc_stats", async () => {
  if (getSetting("statsEnabled") === "off") return { ok: false, text: "That is turned off in Settings." };
  const text = await invoke<string>("pc_stats");
  // A running speed test keeps the card.
  if (!job) {
    if (viewsOn()) showPc(await invoke<Numbers>("pc_numbers"));
    else show("Your PC", text);
  }
  return { ok: true, text: text.split("\n").join("; ") };
});

// disk_space: every fixed drive.
registerEngineAction("disk_space", async () => {
  if (getSetting("statsEnabled") === "off") return { ok: false, text: "That is turned off in Settings." };
  const { drives } = await invoke<Numbers>("pc_numbers");
  if (viewsOn()) showDisk(drives);
  return { ok: true, text: drives.map((d) => `${d.name} ${(d.total - d.used).toFixed(0)} GB free of ${d.total.toFixed(0)} GB`).join("; ") };
});

// battery: the charge, plugged or not.
registerEngineAction("battery", async () => {
  const { battery } = await invoke<Numbers>("pc_numbers");
  if (!battery) return { ok: false, text: "This PC has no battery." };
  if (viewsOn()) showBattery(battery);
  return { ok: true, text: `Battery ${battery.percent}%, ${battery.plugged ? "plugged in" : "not plugged in"}.` };
});

registerEngineAction("speed_test", (args) => {
  if (str(args, "action") === "cancel") {
    cancel();
    return { ok: true, text: "Speed test stopped." };
  }
  if (getSetting("speedTestEnabled") === "off") return { ok: false, text: "That is turned off in Settings." };
  if (job) return { ok: false, text: "A speed test is already running." };
  job = ++count;
  void run(job);
  return { ok: true, text: "Testing now. The card shows the result; say nothing more." };
});
