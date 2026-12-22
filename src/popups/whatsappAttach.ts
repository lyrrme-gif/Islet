// whatsappAttach.ts: the + button of the WhatsApp reply bar (task 147 step 4): choose a file, see its name, send it with the typed words as caption.

// Calling Rust.
import { invoke } from "@tauri-apps/api/core";
// The pop-up this adds to.
import { box, part, currentChat, actions, note, touch } from "./whatsapp";

// Add the button and the file chip to the reply bar. Called once.
export function initWhatsappAttach(): void {
  // The text box.
  const input = part<HTMLInputElement>(".wa-input");
  // The + button.
  const plus = document.createElement("button");
  plus.type = "button";
  plus.className = "wa-plus";
  plus.title = "Attach a file";
  plus.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>`;
  // The chip with the chosen file's name; a click takes the file away.
  const chip = document.createElement("button");
  chip.type = "button";
  chip.className = "wa-file";
  chip.title = "Remove the file";
  // Both go to the left of the text box.
  part(".wa-bar").prepend(plus, chip);
  // The chosen file ("" = none).
  let path = "";
  // Remember the choice and show it.
  const choose = (next: string): void => {
    path = next;
    // The name without its folders.
    chip.textContent = next.split(/[\\/]/).pop() ?? "";
    box.classList.toggle("has-file", next !== "");
    input.placeholder = next ? "Caption (optional)" : "Reply";
    // Tell the bar that send / voice may swap.
    input.dispatchEvent(new Event("input"));
  };
  // + opens the Windows pick window.
  plus.addEventListener("click", () => {
    // While it is open the bar must not close by itself.
    box.classList.add("picking");
    invoke<string | null>("pick_path", { kind: "file" })
      .then((picked) => {
        // Cancel keeps what was there; a closed bar takes nothing.
        if (picked && box.classList.contains("reply")) choose(picked);
        input.focus({ preventScroll: true });
      })
      .catch((error) => note(String(error)))
      .finally(() => {
        box.classList.remove("picking");
        touch();
      });
  });
  // The chip removes the file.
  chip.addEventListener("click", () => choose(""));
  // Send: the file when there is one, else the text as before.
  const before = actions.send;
  actions.send = () => {
    const head = currentChat();
    if (!path || !head) return before();
    // Take it now, so a second press cannot send it twice.
    const sending = path;
    const caption = input.value.trim();
    choose("");
    input.value = "";
    input.dispatchEvent(new Event("input"));
    invoke("whatsapp_send_file", { to: head.last.chat, path: sending, caption }).catch((error) => note(String(error)));
  };
  // A closed pop-up forgets the file.
  window.addEventListener("whatsapp-closed", () => choose(""));
}
