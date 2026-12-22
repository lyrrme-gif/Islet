// network.ts (engine tools): LIVE NETWORK SPEED. The tool shows two graphs (download, upload) that move while the card is up. Not a speed test: it only shows what is flowing now.

// Call Rust commands.
import { invoke } from "@tauri-apps/api/core";
// Register the tool.
import { registerEngineAction } from "../engineActions";
// The view on the island.
import { viewsOn, showNetwork, speedText } from "./views";

// Wait a number of milliseconds.
const wait = (ms: number): Promise<void> => new Promise((done) => window.setTimeout(done, ms));

registerEngineAction("network_speed", async () => {
  try {
    // Two looks one second apart give the speed for the model's answer.
    const [down1, up1] = await invoke<[number, number]>("net_bytes");
    const began = performance.now();
    await wait(1000);
    const [down2, up2] = await invoke<[number, number]>("net_bytes");
    // The real time between the looks, in seconds.
    const seconds = (performance.now() - began) / 1000;
    const down = Math.max(0, down2 - down1) / seconds;
    const up = Math.max(0, up2 - up1) / seconds;
    if (viewsOn()) showNetwork(down, up);
    return { ok: true, text: `Right now: download ${speedText(down)}, upload ${speedText(up)}.` };
  } catch (error) {
    return { ok: false, text: `I could not read the network speed: ${error instanceof Error ? error.message : String(error)}` };
  }
});
