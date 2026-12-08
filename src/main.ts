// Find the empty box (id "app") that index.html gave us; this is where the island will live.
const app = document.querySelector<HTMLDivElement>("#app");

// If the box does not exist, something is wrong with index.html, so stop with a clear message.
if (!app) throw new Error("Box #app not found in index.html");

// Write a line in the browser's console (press F12 to see it) so we know our code ran.
console.log("Lyrr's-Notch started, box found:", app);