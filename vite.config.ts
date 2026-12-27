// Bring in defineConfig: a helper that makes our settings get checked by TypeScript.
import { defineConfig } from "vite";
// "resolve" builds a full file path from pieces, so Vite knows exactly which HTML files are our pages.
import { resolve } from "path";

// Export the settings Vite (our dev server) should use.
// In the Tauri library only: use the preview's fake connection when there is one, else the real one (mocks.js writes to it, so it is left alone).
const previewStub = {
  name: "islet-preview-stub", // a name for error messages
  enforce: "pre" as const, // run before other steps
  transform(code: string, id: string) { // called for every file
    if (!id.includes("@tauri-apps/api") || id.includes("mocks")) return; // other files stay as they are
    return code.replace(/window\.__TAURI_INTERNALS__/g, "(window.isletStub ?? window.__TAURI_INTERNALS__)"); // stub first
  },
};

export default defineConfig({
  plugins: [previewStub], // lets the settings preview run inside the app
  optimizeDeps: { exclude: ["@tauri-apps/api"] }, // so the step above also applies while developing

  // Settings for the dev server (the thing that serves the page while we work).
  server: {
    // Settings for how the server watches files for changes.
    watch: {
      // Do NOT watch the src-tauri folder: Rust writes the compiled program there (src-tauri/target) and Windows reports those files as "busy", which printed the EBUSY errors. The page does not need anything from that folder.
      // Also not the native folder: the C++ helper is built there, which gave the same "busy" errors.
      ignored: ["**/src-tauri/**", "**/native/**"], // both folders are left alone
    },
  },
  // Settings for "npm run build" (the finished program).
  build: {
    // Rollup is the tool inside Vite that packs the files together.
    rollupOptions: {
      // Our two pages: the island (index.html) and the settings window (settings.html). Without this list the build would only pack the island.
      input: {
        // The island page. "import.meta.dirname" is the folder this config file lives in.
        main: resolve(import.meta.dirname, "index.html"),
        // The settings window page.
        settings: resolve(import.meta.dirname, "settings.html"),
        // One desktop widget (src/desktop/).
        desktop: resolve(import.meta.dirname, "desktop.html"),
        startmenu: resolve(import.meta.dirname, "startmenu.html"), // the Start menu
        // The live wallpaper page (a muted video behind the desktop icons, see wallpaper.html and src-tauri/src/wallpaper.rs).
        wallpaper: resolve(import.meta.dirname, "wallpaper.html"),
      },
    },
  },
});
