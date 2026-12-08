// Bring in initNotch, the function that makes the islands work, from notch.ts.
import { initNotch } from "./notch";

// Find the container box (id "app") that index.html gave us.
const app = document.querySelector<HTMLDivElement>("#app");
// Find ALL the island boxes (every box with class "notch"). querySelectorAll gives a list, not just one box.
const notches = document.querySelectorAll<HTMLDivElement>(".notch");

// If the container or the islands are missing, something is wrong with index.html, so stop with a clear message.
if (!app || notches.length === 0) throw new Error("Box #app or boxes with class notch not found in index.html");

// Start the islands: from now on a click opens and closes them. Array.from turns the list into a normal array.
initNotch(Array.from(notches));
