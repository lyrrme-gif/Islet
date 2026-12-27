// main.ts: desktop.html is either one widget or the gallery.
import { loadSettings } from "../settingsStore"; // the saved settings
loadSettings(); // read them before anything asks
if (location.hash === "#gallery") void import("./gallery"); // the list of widgets
else if (location.hash === "#guides") void import("./guides"); // the snapping lines
else if (location.hash === "#taskbar") void import("./taskbar"); // the Islet taskbar
else if (location.hash === "#peek") void import("./peek"); // the taskbar's preview
else if (location.hash === "#panel") void import("./panel"); // the taskbar's own panel
else if (location.hash === "#done") void import("./done"); // the button that ends edit mode
else void import("./size").then((s) => s.applySize().catch((e) => console.warn("size", e))).then(() => import("./widget")); // size it, then one widget
