// main.ts: desktop.html is either one widget or the gallery.
import { loadSettings } from "../settingsStore"; // the saved settings
loadSettings(); // read them before anything asks
if (location.hash === "#gallery") void import("./gallery"); // the list of widgets
else void import("./widget"); // one widget
