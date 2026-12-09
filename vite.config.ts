// Bring in defineConfig: a helper that makes our settings get checked by TypeScript.
import { defineConfig } from "vite";

// Export the settings Vite (our dev server) should use.
export default defineConfig({
  // Settings for the dev server (the thing that serves the page while we work).
  server: {
    // Settings for how the server watches files for changes.
    watch: {
      // Do NOT watch the src-tauri folder: Rust writes the compiled program there (src-tauri/target) and Windows reports those files as "busy", which printed the EBUSY errors. The page does not need anything from that folder.
      ignored: ["**/src-tauri/**"],
    },
  },
});
