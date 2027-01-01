// Starts the Codex program and talks to it, one JSON message per line (Opensky's `Server` in app/codex.js).
// NOT run against a real Codex yet. Left to port: the turn loop, proxy settings, Opensky's own copy of Codex.

use serde_json::{json, Value}; // the messages
use std::io::{BufRead, BufReader, Write}; // reading and writing lines
use std::path::PathBuf; // file places
use std::process::{Child, ChildStdin, Command, Stdio}; // running a program
use std::sync::mpsc::{self, Receiver}; // messages from the reading thread
use std::time::{Duration, Instant}; // the time limit

// The program and its first arguments: codex.exe, or node with the npm script.
pub fn command(folders: &[PathBuf]) -> Option<(PathBuf, Vec<PathBuf>)> {
    folders.iter().find_map(|folder| {
        let exe = folder.join("codex.exe");
        if exe.is_file() {
            return Some((exe, Vec::new()));
        }
        let script = folder.join(r"node_modules\@openai\codex\bin\codex.js"); // installed with npm
        script.is_file().then(|| (PathBuf::from("node.exe"), vec![script]))
    })
}

// Where Codex is usually installed, then everything on the search path.
pub fn folders() -> Vec<PathBuf> {
    let variable = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut all = Vec::new();
    if let Some(home) = variable("USERPROFILE") {
        all.push(home.join(r".local\bin"));
        all.push(home.join(r".codex\packages\standalone\current\bin"));
    }
    all.extend(variable("APPDATA").map(|data| data.join("npm")));
    all.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths));
    all
}

// A running Codex.
pub struct Server {
    child: Child,                // the program
    input: ChildStdin,           // we write here
    messages: Receiver<Value>,   // it writes here
    next: u64,                   // number of the last request
    pub events: Vec<Value>,      // messages that are not answers, for the turn loop
}

impl Server {
    // Starts Codex with only the settings above and without any API key of ours.
    pub fn start() -> Result<Server, String> {
        use std::os::windows::process::CommandExt; // to hide the console
        let fail = || "Could not launch Codex. Check the CLI installation.".to_string();
        let (program, first) = command(&folders()).ok_or("Sign in with ChatGPT in Settings first.")?;
        let mut run = Command::new(program);
        run.args(first).args(["app-server", "--stdio"]);
        for setting in crate::skycodex::SETTINGS {
            run.args(["-c", setting]);
        }
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().to_ascii_uppercase().ends_with("_API_KEY") {
                run.env_remove(&name); // Codex must use the ChatGPT sign-in
            }
        }
        run.current_dir(std::env::temp_dir()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        run.creation_flags(0x0800_0000); // no console window
        let mut child = run.spawn().map_err(|_| fail())?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return Err(fail()) };
        let (send, messages) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let Ok(message) = serde_json::from_str::<Value>(&line) else { continue }; // not JSON: skip
                if send.send(message).is_err() {
                    break; // nobody is listening
                }
            }
        });
        Ok(Server { child, input, messages, next: 0, events: Vec::new() })
    }

    // Writes one message.
    pub fn send(&mut self, message: &Value) -> Result<(), String> {
        writeln!(self.input, "{message}").map_err(|_| "Codex disconnected.".to_string())
    }

    // Asks and waits up to 30 seconds for the answer.
    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        self.send(&json!({"id": id, "method": method, "params": params}))?;
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let message = self.messages.recv_timeout(left).map_err(|_| format!("Codex timed out during {method}"))?;
            if !message["method"].is_null() {
                if !message["id"].is_null() && message["method"] != "item/tool/call" {
                    // Codex asks something we never allow.
                    self.send(&json!({"id": message["id"], "error": {"code": -32601, "message": "Unsupported request"}}))?;
                } else {
                    self.events.push(message);
                }
            } else if message["id"] == id {
                if message["error"].is_null() {
                    return Ok(message["result"].clone());
                }
                return Err(match crate::skycodex::failure(&message["error"], "Codex request failed.") {
                    crate::skycodex::Failure::SignIn => "Sign in with ChatGPT in Settings.".to_string(),
                    crate::skycodex::Failure::Service(status) => format!("ChatGPT returned {status}."),
                    crate::skycodex::Failure::Message(words) => words,
                });
            }
        }
    }
}

impl Server {
    // The next message that is not an answer: a kept one first, then a new one.
    pub fn next_event(&mut self, patience: Duration) -> Result<Value, String> {
        if !self.events.is_empty() {
            return Ok(self.events.remove(0));
        }
        self.messages.recv_timeout(patience).map_err(|_| "Codex disconnected.".to_string())
    }
}

impl Drop for Server {
    // Never leave Codex running.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)] // only built for tests
mod tests {
    // No folder, no program.
    #[test]
    fn finds_nothing_in_nowhere() {
        assert!(super::command(&[std::path::PathBuf::from(r"Z:\no\such\folder")]).is_none());
    }
}