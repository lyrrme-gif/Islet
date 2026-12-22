// whatsappPanel.ts: the WhatsApp box in Settings (task 147): how the link is doing, the QR code to scan, and Log out.

// Calling the Rust commands.
import { invoke } from "@tauri-apps/api/core";

// What Rust answers to whatsapp_status.
type Status = { state: string; qr: string; error: string };

// The words shown for each state.
const WORDS: Record<string, string> = {
  off: "Off",
  starting: "Starting...",
  qr: "On your phone: WhatsApp > Linked devices > Link a device, then scan this",
  open: "Linked",
  closed: "Connection lost, trying again...",
  stopped: "Stopped",
};

// Build the box.
export function makeWhatsappPanel(): HTMLElement {
  // The box around the parts.
  const box = document.createElement("div");
  box.className = "wa-box";
  // The line with the state.
  const words = document.createElement("div");
  words.className = "keystatus";
  words.textContent = "Checking...";
  // The place of the QR code.
  const code = document.createElement("div");
  code.className = "wa-qr";
  // The Log out button, only shown while linked.
  const logout = document.createElement("button");
  logout.type = "button";
  logout.className = "reset";
  logout.textContent = "Log out";
  logout.hidden = true;
  // The QR picture now on screen, so it is only redrawn when it changes.
  let shown = "";
  // Ask Rust and draw the answer.
  const refresh = (): void => {
    invoke<Status>("whatsapp_status")
      .then((status) => {
        // The state in words, with the reason when there is one.
        words.textContent = (WORDS[status.state] ?? status.state) + (status.error ? ": " + status.error : "");
        // Green when linked.
        words.classList.toggle("set", status.state === "open");
        // A new QR code (the SVG is made by our own Rust code).
        if (status.qr !== shown) {
          shown = status.qr;
          code.innerHTML = status.qr;
        }
        // Log out only makes sense once linked.
        logout.hidden = status.state !== "open" && status.state !== "closed";
      })
      // No Rust (a plain browser).
      .catch(() => (words.textContent = "Needs the app"));
  };
  // A click unlinks this PC; the button rests until Rust is done.
  logout.addEventListener("click", () => {
    logout.disabled = true;
    invoke("whatsapp_logout")
      .catch((error) => (words.textContent = String(error)))
      .finally(() => (logout.disabled = false));
  });
  // Put the parts into the box.
  box.append(words, code, logout);
  // Show the state now.
  refresh();
  // Then once a second, until the box leaves the page.
  const timer = window.setInterval(() => (box.isConnected ? refresh() : window.clearInterval(timer)), 1000);
  return box;
}
