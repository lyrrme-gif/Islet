// Running a packaged speech server (Whisper) for as long as the program is open, ported from
// app/whisper.js (MIT). Windows only. Not used by the engine: Islet hears words with its own
// model. Left out: the Mac builds; starting again on the next request is the caller's job.

use crate::skymemory::keep_in_memory; // stop Windows moving it to the disk
use crate::skysound::wave; // makes a WAV file
use std::net::TcpListener; // to find a free port
use std::os::windows::process::CommandExt; // Windows process options
use std::path::{Path, PathBuf}; // folders
use std::process::{Child, Command, Stdio}; // starting programs
use std::time::{Duration, Instant}; // time limits

pub const MODEL: &str = "ggml-base-q5_1.bin"; // the pinned model
pub const MODEL_SHA256: &str = "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898"; // its checksum
const ILLEGAL_INSTRUCTION: i32 = 0xc000001du32 as i32; // the processor cannot run this build
const HIDDEN: u32 = 0x0800_0000; // no window
const HIDDEN_ABOVE_NORMAL: u32 = 0x0800_0000 | 0x0000_8000; // no window; a little ahead of others

/// The server programs, fastest first. ARM has only one.
pub fn programs(arch: &str) -> &'static [&'static str] {
    if arch == "arm64" { &["whisper-server.exe"] } else { &["whisper-server.exe", "whisper-server-compat.exe"] }
}

/// Everything that must be in the folder.
pub fn files(arch: &str) -> Vec<&'static str> {
    [programs(arch), &[MODEL, "LICENSE"]].concat()
}

/// Is the package complete?
pub fn available(folder: &Path, arch: &str) -> bool {
    files(arch).iter().all(|name| folder.join(name).is_file())
}

/// Leave one processor free: the threads wait for each other.
pub fn threads(processors: usize) -> usize {
    processors.saturating_sub(1).clamp(1, 4)
}

// The words it is started with. The model path is relative: other letters can break it.
fn arguments(port: u16, path: &str, processors: usize) -> Vec<String> {
    let (port, threads) = (port.to_string(), threads(processors).to_string());
    ["--host", "127.0.0.1", "--port", &port, "--threads", &threads, "--request-path", path, "--model", MODEL].map(str::to_string).to_vec()
}

// One upload in the "form" shape: a second of silence and the answer format.
fn silence_form(boundary: &str) -> Vec<u8> {
    let mut body = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"silence.wav\"\r\nContent-Type: audio/wav\r\n\r\n").into_bytes();
    body.extend(wave(&[0u8; 32000], 16000)); // the silence
    body.extend(format!("\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"response_format\"\r\n\r\njson\r\n--{boundary}--\r\n").into_bytes());
    body
}

/// A server that has proved it works. Dropping it stops the program.
pub struct Server {
    child: Child,
    pub url: String,         // where to send sound
    pub program: PathBuf,    // which build runs
    pub warm: Duration,      // how long the first transcription took
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill(); // stop it
        let _ = self.child.wait(); // and collect it
    }
}

/// What to start and how.
pub struct Launch<'a> {
    pub program: PathBuf, // the program file
    pub folder: &'a Path, // where it runs
    pub limit: Duration,  // how long it may take to answer
    pub speech: bool,     // true = Whisper: run a little ahead, transcribe silence first
}

/// Why one start failed.
#[derive(Debug)]
pub enum Fail {
    Timeout,            // it had a full minute
    Exit(Option<i32>),  // it ended by itself
    Other(String),      // anything else
}

/// Start one program and wait until it answers. `arguments` gets the port and the secret path.
pub fn open(launch: &Launch, arguments: impl Fn(u16, &str) -> Vec<String>, stopped: &impl Fn() -> bool) -> Result<Server, Fail> {
    let limit = launch.limit;
    let other = |e: std::io::Error| Fail::Other(e.to_string());
    let port = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map_err(other)?.port(); // free right now
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|e| Fail::Other(e.to_string()))?;
    // Web pages can call a local port, so the path is a secret.
    let path: String = format!("/{}", random.iter().map(|b| format!("{b:02x}")).collect::<String>());
    let child = Command::new(&launch.program)
        .args(arguments(port, &path))
        .current_dir(launch.folder)
        .creation_flags(if launch.speech { HIDDEN_ABOVE_NORMAL } else { HIDDEN })
        .stdin(Stdio::piped()) // the server ends when this closes, even after a crash
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(other)?;
    let mut server = Server { child, url: format!("http://127.0.0.1:{port}{path}"), program: launch.program.clone(), warm: Duration::ZERO };
    // A local address: no certificates, no proxy, no redirects.
    let agent = ureq::AgentBuilder::new().redirects(0).timeout(limit).build();
    let started = Instant::now();
    loop {
        if let Ok(Some(status)) = server.child.try_wait() {
            return Err(Fail::Exit(status.code()));
        }
        if stopped() {
            return Err(Fail::Other("Islet is closing.".into()));
        }
        if started.elapsed() > limit {
            return Err(Fail::Timeout);
        }
        let health = agent.get(&format!("{}/health", server.url)).call().ok().and_then(|r| r.into_string().ok());
        if health.and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).is_some_and(|v| v["status"] == "ok") {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if !launch.speech {
        return Ok(server);
    }
    // Transcribe silence once: an unsupported processor shows now, not when someone speaks.
    let boundary = "islet-silence";
    let first = Instant::now();
    let sent = agent.post(&format!("{}/inference", server.url)).set("Content-Type", &format!("multipart/form-data; boundary={boundary}")).send_bytes(&silence_form(boundary));
    if let Err(error) = sent {
        std::thread::sleep(Duration::from_millis(500)); // a crash's exit code arrives a moment later
        return Err(match server.child.try_wait() {
            Ok(Some(status)) => Fail::Exit(status.code()),
            _ => Fail::Other(error.to_string()),
        });
    }
    server.warm = first.elapsed();
    keep_in_memory(server.child.id()); // if Windows refuses it is only slower
    Ok(server)
}

/// Start the server, trying three times. A build the processor cannot run is skipped.
pub fn start(folder: &Path, arch: &str, stopped: impl Fn() -> bool) -> Result<Server, String> {
    let mut builds = programs(arch);
    let mut why = String::from("Islet is closing.");
    for _ in 0..3 {
        if stopped() {
            break;
        }
        let launch = Launch { program: folder.join(builds[0]), folder, limit: Duration::from_secs(60), speech: true };
        let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
        match open(&launch, |port, path| arguments(port, path, processors), &stopped) {
            Ok(server) => return Ok(server),
            Err(Fail::Timeout) => return Err("The speech server did not answer.".into()),
            Err(Fail::Exit(code)) => {
                why = format!("{} exited with {}.", builds[0], code.map_or("no code".into(), |c| c.to_string()));
                if code == Some(ILLEGAL_INSTRUCTION) && builds.len() > 1 {
                    builds = &builds[1..]; // stay on the compatible one
                }
            }
            Err(Fail::Other(text)) => why = text,
        }
    }
    Err(why)
}

#[cfg(test)] // only built for tests; no server is started
mod tests {
    use super::*; // the code above

    #[test]
    fn knows_its_files_and_arguments() {
        assert_eq!(files("arm64"), ["whisper-server.exe", MODEL, "LICENSE"]);
        assert_eq!(programs("x64").len(), 2);
        assert_eq!([threads(1), threads(4), threads(32)], [1, 3, 4]);
        assert_eq!(arguments(80, "/p", 8)[3], "80");
        assert!(silence_form("b").ends_with(b"--b--\r\n"));
        assert!(!available(Path::new("no-such-folder"), "x64"));
    }

    #[test]
    fn a_missing_program_is_reported() {
        assert!(start(Path::new("no-such-folder"), "x64", || false).is_err());
    }
}
