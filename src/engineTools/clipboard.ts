// clipboard.ts (engine tools): THE CLIPBOARD TOOLS OF THE VOICE ENGINE (task 139, P6). Two small tools; the model chains them to do the rest: "translate what I copied", "summarize this", "fix my spelling" = clipboard_read (the model gets the copied text), the model does the work itself, then clipboard_write (the result goes back on the clipboard and into the Clipboard tab as a new card). No extra model call is needed, so it stays fast. The real clipboard work is done in Rust (clipboard.rs); the matching rows are in enginepage.rs.

// invoke = call a Rust command.
import { invoke } from "@tauri-apps/api/core";
// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// Reading the model's arguments.
import { str } from "./args";

// What the Rust command clipboard_read_text sends back.
type ClipRead = { kind: string; text: string; truncated: boolean; names: string[] };

// clipboard_read: tell the model what is on the clipboard now.
registerEngineAction("clipboard_read", async () => {
  // Ask Rust; a busy clipboard comes back as an error text.
  let got: ClipRead;
  try {
    got = await invoke<ClipRead>("clipboard_read_text");
  } catch (error) {
    return { ok: false, text: String(error) };
  }
  // A text: hand it to the model (and say when it was cut).
  if (got.kind === "text") {
    const cut = got.truncated ? " (only the first part, the text is longer)" : "";
    return { ok: true, text: `The clipboard holds this text${cut}:\n${got.text}`, chip: { text: "Read clipboard", icon: "info", tone: "info" } };
  }
  // Files: only their names.
  if (got.kind === "files") {
    return { ok: true, text: `The clipboard holds ${got.names.length} file(s), not text: ${got.names.join(", ")}.`, chip: { text: "Files on clipboard", icon: "info", tone: "info" } };
  }
  // A picture: there is no text to work with.
  if (got.kind === "image") {
    return { ok: true, text: "The clipboard holds a picture, not text.", chip: { text: "Picture on clipboard", icon: "info", tone: "info" } };
  }
  // Nothing usable (or a private copy such as a password, which is never read).
  return { ok: false, text: "The clipboard has no text to read." };
});

// clipboard_write: put a text on the clipboard.
registerEngineAction("clipboard_write", async (args) => {
  // The text to copy.
  const text = str(args, "text");
  // Nothing to copy.
  if (!text) return { ok: false, text: "I need the text to put on the clipboard." };
  // Ask Rust to copy it (it also adds a card to the Clipboard tab).
  try {
    await invoke<string>("clipboard_write_text", { text });
  } catch (error) {
    return { ok: false, text: String(error) };
  }
  // The chip says it is ready to paste.
  return { ok: true, text: "It is on the clipboard now; Ctrl+V pastes it.", chip: { text: "Copied", icon: "check", tone: "good" } };
});
