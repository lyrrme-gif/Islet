// Bring in initNotch, the function that makes the island work, from notch.ts.
import { initNotch } from "./notch";

// Find the container box (id "app") that index.html gave us.
const app = document.querySelector<HTMLDivElement>("#app");
// Find the pill box (id "notch") inside it.
const notch = document.querySelector<HTMLDivElement>("#notch");

// If either box is missing, something is wrong with index.html, so stop with a clear message.
if (!app || !notch) throw new Error("Box #app or #notch not found in index.html");

// Start the island: from now on a click opens and closes it.
initNotch(notch);