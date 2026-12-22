// bridge.js: links Islet to WhatsApp as a linked device (like WhatsApp Web). Rust starts it and talks to it in JSON lines.
// Out: qr, open, close, message, sent. In: send, send_file, logout, quit. Run: node bridge.js <login folder> <media folder>
// Unofficial: WhatsApp does not allow third-party apps, so there is a small risk for the account. No bulk or automatic sending.
const fs = require("fs"); // reading and writing files
const path = require("path"); // building file paths
const readline = require("readline"); // reading commands line by line
const baileys = require("@whiskeysockets/baileys"); // the library that speaks WhatsApp
const logger = require("pino")({ level: "silent" }); // the library's log, switched off
const [authDir, mediaDir] = process.argv.slice(2); // the two folders Rust gave us
const out = (data) => process.stdout.write(JSON.stringify(data) + "\n"); // send one line to Rust
let sock = null; // the live connection
const names = new Map(); // chat id -> the best name we know
const avatars = new Map(); // chat id -> the address of its picture ("" = none)
const muted = new Map(); // chat id -> until when it is muted (-1 = for ever)

// Is this chat muted right now?
function isMuted(chat) {
  const until = muted.get(chat); // the end time we were told
  if (!until) return false; // not muted
  return until < 0 || (until > 1e12 ? until : until * 1000) > Date.now(); // for ever, or not over yet (seconds or milliseconds)
}

// Take off the wrappers WhatsApp puts around some messages.
function unwrap(msg) {
  const inner = msg?.ephemeralMessage?.message || msg?.documentWithCaptionMessage?.message; // disappearing chat or captioned file
  return inner ? unwrap(inner) : msg; // repeat until bare
}

// Tell Rust about one new message.
async function relay(m) {
  const chat = m.key?.remoteJid; // which chat
  if (!chat || m.key.fromMe || chat === "status@broadcast" || chat.endsWith("@newsletter") || isMuted(chat)) return; // only real incoming messages from chats that are not muted
  const msg = unwrap(m.message); // the content
  if (!msg) return; // nothing to show
  const kind = msg.imageMessage ? "image" : msg.audioMessage ? "audio" : msg.videoMessage ? "video" : msg.documentMessage ? "file" : "text"; // its type
  const text = msg.conversation || msg.extendedTextMessage?.text || msg.imageMessage?.caption || msg.videoMessage?.caption || msg.documentMessage?.fileName || ""; // its words
  if (kind === "text" && !text) return; // reactions, receipts and so on
  let file = ""; // where the photo or audio was saved
  const media = msg.imageMessage || msg.audioMessage || msg.videoMessage; // these are downloaded
  if (media && !media.viewOnce && Number(media.fileLength) < (kind === "video" ? 20e6 : 12e6)) { // view-once is never saved, huge files are skipped
    try {
      const data = await baileys.downloadMediaMessage(m, "buffer", {}, { logger, reuploadRequest: sock.updateMediaMessage }); // fetch it
      file = path.join(mediaDir, m.key.id.replace(/\W/g, "") + (kind === "image" ? ".jpg" : kind === "video" ? ".mp4" : ".ogg")); // a safe file name
      fs.mkdirSync(mediaDir, { recursive: true }); // make the folder
      fs.writeFileSync(file, data); // save it
    } catch {
      file = ""; // could not load: show the message without it
    }
  }
  if (chat.endsWith("@g.us") && !names.has(chat)) names.set(chat, (await sock.groupMetadata(chat).catch(() => null))?.subject || "Group"); // group title
  const from = m.pushName || chat.split("@")[0]; // the sender's own name, or number
  if (!avatars.has(chat)) avatars.set(chat, (await sock.profilePictureUrl(chat, "preview").catch(() => "")) || ""); // ask for the picture once
  out({ event: "message", avatar: avatars.get(chat), chat, id: m.key.id, name: names.get(chat) || from, from, kind, text, file, ts: Number(m.messageTimestamp) }); // send it
}

// Connect, and connect again when the line drops.
async function start() {
  const { state, saveCreds } = await baileys.useMultiFileAuthState(authDir); // the saved login
  const version = await baileys.fetchLatestBaileysVersion().then((r) => r.version).catch(() => undefined); // newest protocol number
  sock = baileys.default({ auth: state, logger, version, browser: ["Islet", "Desktop", "1.0"], markOnlineOnConnect: false, syncFullHistory: false }); // open it; the phone keeps getting notifications
  sock.ev.on("creds.update", saveCreds); // keep the login up to date
  const learn = (list) => list.forEach((c) => c.name && names.set(c.id, c.name)); // remember names saved on the phone
  sock.ev.on("contacts.upsert", learn); // new contacts
  sock.ev.on("contacts.update", learn); // changed contacts
  const mutes = (list) => list.forEach((c) => "muteEndTime" in c && muted.set(c.id, Number(c.muteEndTime || 0))); // remember muted chats
  sock.ev.on("chats.upsert", mutes); // new chats
  sock.ev.on("chats.update", mutes); // changed chats
  sock.ev.on("connection.update", ({ qr, connection, lastDisconnect }) => { // the line's state
    if (qr) out({ event: "qr", qr }); // show this as a QR code to link
    if (connection === "open") out({ event: "open" }); // linked and online
    if (connection !== "close") return; // nothing else to do
    const loggedOut = lastDisconnect?.error?.output?.statusCode === baileys.DisconnectReason.loggedOut; // unlinked on the phone?
    out({ event: "close", loggedOut }); // tell Rust
    if (loggedOut) { fs.rmSync(authDir, { recursive: true, force: true }); process.exit(0); } // forget the login
    setTimeout(start, 5000); // otherwise try again
  });
  sock.ev.on("messages.upsert", ({ messages, type }) => type === "notify" && messages.forEach((m) => relay(m).catch(() => {}))); // new messages only, no history
}

// One command from Rust.
async function run(cmd) {
  if (cmd.cmd === "quit") process.exit(0); // stop
  if (cmd.cmd === "logout") { // unlink this PC
    await sock.logout().catch(() => {}); // tell the phone (may fail when offline)
    fs.rmSync(authDir, { recursive: true, force: true }); // forget the login
    process.exit(0); // Islet starts a fresh helper
  }
  if (cmd.cmd === "send") await sock.sendMessage(cmd.to, { text: cmd.text }); // a written reply
  if (cmd.cmd === "send_file") { // a photo, video, voice note or any file
    const data = fs.readFileSync(cmd.path); // read it
    const body = cmd.kind === "image" ? { image: data, caption: cmd.caption } // a photo
      : cmd.kind === "video" ? { video: data, caption: cmd.caption } // a video
      : cmd.kind === "voice" ? { audio: data, ptt: true, mimetype: "audio/ogg; codecs=opus", seconds: cmd.seconds } // a voice note (needs ogg / opus)
      : { document: data, fileName: path.basename(cmd.path), mimetype: "application/octet-stream", caption: cmd.caption }; // any other file
    try {
      await sock.sendMessage(cmd.to, body); // send it
    } finally {
      if (cmd.temporary) fs.rmSync(cmd.path, { force: true }); // a recording made only for this message is removed
    }
  }
  out({ event: "sent", to: cmd.to, ok: true }); // report success
}

const input = readline.createInterface({ input: process.stdin }); // commands from Rust
input.on("line", (line) => { // one per line
  let cmd; // the command
  try { cmd = JSON.parse(line); } catch { return; } // ignore broken lines
  run(cmd).catch((e) => out({ event: "sent", to: cmd.to, ok: false, error: String(e.message || e) })); // report failure
});
input.on("close", () => process.exit(0)); // Islet closed: stop too
start(); // go