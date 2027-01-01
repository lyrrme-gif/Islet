// Drives one live voice conversation: opens the socket, sends the settings and passes
// messages between the service and the conversation rules. Blocks, so give it its own thread.
// Not used by the engine yet. No reconnecting yet.
#![allow(dead_code)] // nothing calls it yet

use crate::skygemini::{ending, opening_failure, refused_status}; // words for Gemini failures
use crate::skygemini_turn::{Host, Live}; // the Gemini conversation
use crate::skygemini_wire::{google_audio, google_read, google_setup, google_url, router_audio, router_read, router_setup, router_url}; // Gemini messages
use crate::skyrealtime::{connection_failure, refused, session}; // OpenAI words and settings
use crate::skyrealtime_turn::Rounds; // the OpenAI conversation
use crate::skysocket::{End, Socket}; // the connection
use serde_json::{json, Value}; // messages are JSON
use std::sync::mpsc::{Receiver, TryRecvError}; // orders from the app

#[derive(Clone, Copy, PartialEq)] // a plain label
pub enum Service { Google, Router, OpenAi }

/// What the app can ask of a running conversation.
pub enum Order {
    Text(String),  // a typed request
    Sound(String), // a piece of the microphone, as base64
    Stop,          // end the conversation
}

// The real host, except that messages are collected here first and then put on the socket.
struct Queued<'a, H: Host> { real: &'a mut H, out: Vec<Value> }

impl<H: Host> Host for Queued<'_, H> {
    fn send(&mut self, message: Value) { self.out.push(message) } // kept for the socket
    fn frame(&mut self) -> Option<String> { self.real.frame() } // everything else goes straight through
    fn version(&mut self) -> u64 { self.real.version() }
    fn now(&mut self) -> u64 { self.real.now() }
    fn wait(&mut self, ms: u64) { self.real.wait(ms) }
    fn observe(&mut self, frame: &str) -> Option<String> { self.real.observe(frame) }
    fn act(&mut self, steps: &Value) -> Result<String, String> { self.real.act(steps) }
    fn unsent(&mut self) -> bool { self.real.unsent() }
    fn status(&mut self, text: &str) { self.real.status(text) }
    fn done(&mut self, reply: &str) { self.real.done(reply) }
    fn missed(&mut self, out: bool) { self.real.missed(out) }
    fn cancel(&mut self) { self.real.cancel() }
    fn cost(&mut self, dollars: f64) { self.real.cost(dollars) }
}

// A stopped connection, in words for the person.
fn words(service: Service, model: &str, end: End) -> String {
    match (service, end) {
        (Service::OpenAi, End::Refused(status)) => refused(status).to_string(),
        (_, End::Refused(status)) => refused_status(status),
        (Service::OpenAi, End::Failed(error)) => connection_failure(&error).to_string(),
        (_, End::Failed(error)) => opening_failure(&error).to_string(),
        (Service::OpenAi, End::Closed(..)) => "Disconnected. Try again.".to_string(),
        (_, End::Closed(code, reason)) => ending(code, &reason, model),
    }
}

/// Talk until told to stop or something fails.
pub fn run(service: Service, key: &str, model: &str, preferences: &str, tool: &Value, orders: Receiver<Order>, host: &mut impl Host) -> Result<(), String> {
    let address = match service {
        Service::Google => google_url(key), // the key is in the address
        Service::Router => router_url(model),
        Service::OpenAi => format!("wss://api.openai.com/v1/realtime?model={model}"),
    };
    run_on(&address, service, key, model, preferences, tool, orders, host)
}

// The same, with the address given (so a test can use a server on this PC).
fn run_on(address: &str, service: Service, key: &str, model: &str, preferences: &str, tool: &Value, orders: Receiver<Order>, host: &mut impl Host) -> Result<(), String> {
    let bearer = format!("Bearer {key}"); // how the key travels in a header
    let headers: Vec<(&'static str, &str)> = if service == Service::Google { vec![] } else { vec![("authorization", bearer.as_str())] };
    let fail = |end| words(service, model, end); // turns a failure into words
    let mut socket = Socket::open(address, &headers).map_err(fail)?; // connect
    let mut gemini = Live::default(); // used for Gemini
    gemini.direct = service == Service::Google; // which kind of messages
    let mut openai = Rounds::default(); // used for OpenAI
    let mut host = Queued { real: host, out: Vec::new() }; // collects what to send
    let mut ready = service == Service::OpenAi; // Gemini must confirm the settings first
    let mut waiting: Vec<String> = Vec::new(); // requests typed before that
    match service {
        Service::Google => host.out.push(google_setup(model, preferences, tool, None)), // Google takes settings at once
        Service::OpenAi => host.out.push(session(model, preferences, tool)), // so does OpenAI
        Service::Router => {} // OpenRouter asks for them
    }
    loop {
        match orders.try_recv() {
            Ok(Order::Text(text)) => waiting.push(text), // sent below when ready
            Ok(Order::Sound(data)) if ready => {
                if service != Service::OpenAi { gemini.streaming = true } // sound is going out
                host.out.push(match service {
                    Service::Google => google_audio(&data),
                    Service::Router => router_audio(&data),
                    Service::OpenAi => json!({ "type": "input_audio_buffer.append", "audio": data }),
                });
            }
            Ok(Order::Sound(_)) | Err(TryRecvError::Empty) => {} // too early, or nothing to do
            Ok(Order::Stop) | Err(TryRecvError::Disconnected) => break,
        }
        if ready {
            for text in waiting.drain(..) {
                if service == Service::OpenAi { openai.ask(&text, &mut host)? } else { gemini.ask(&text, &mut host)? }
            }
        }
        for message in host.out.drain(..) { socket.send(&message).map_err(fail)? } // put it on the socket
        if let Some(text) = socket.poll().map_err(fail)? {
            let value: Value = serde_json::from_str(&text).map_err(|_| "Invalid message from the live service.")?;
            if service == Service::OpenAi {
                openai.receive(&value, &mut host)?;
            } else {
                let event = if service == Service::Google { google_read(&value) } else { router_read(&value) };
                if event.setup { host.out.push(router_setup(preferences, tool)) } // asked for the settings
                ready |= event.ready; // now requests may go
                gemini.receive(event, &mut host)?;
            }
        }
        if service == Service::OpenAi { openai.tick(&mut host) } else if ready { gemini.tick(&mut host)? } // timed jobs
        for message in host.out.drain(..) { socket.send(&message).map_err(fail)? }
    }
    socket.close(); // say goodbye
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[derive(Default)] // starts empty
    struct Pretend { ended: Vec<String> }

    impl Host for Pretend {
        fn send(&mut self, _: Value) {}
        fn frame(&mut self) -> Option<String> { Some("picture".into()) }
        fn version(&mut self) -> u64 { 1 }
        fn now(&mut self) -> u64 { 0 }
        fn wait(&mut self, _: u64) {}
        fn observe(&mut self, _: &str) -> Option<String> { None }
        fn act(&mut self, _: &Value) -> Result<String, String> { Ok(String::new()) }
        fn unsent(&mut self) -> bool { false }
        fn status(&mut self, _: &str) {}
        fn done(&mut self, reply: &str) { self.ended.push(reply.to_string()) }
        fn missed(&mut self, _: bool) {}
        fn cancel(&mut self) {}
        fn cost(&mut self, _: f64) {}
    }

    #[test]
    fn a_typed_request_goes_there_and_back() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); // any free port
        let address = format!("ws://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut ws = tungstenite::accept(listener.accept().unwrap().0).unwrap();
            loop {
                let message: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
                if message["type"] != "response.create" { continue } // settings and picture
                let done = json!({"type": "response.done", "response": {"status": "completed", "metadata": message["response"]["metadata"], "output": []}});
                ws.send(tungstenite::Message::text(done.to_string())).unwrap();
                break;
            }
            ws.close(None).unwrap();
            while ws.read().is_ok() {} // finish closing
        });
        let (orders, inbox) = std::sync::mpsc::channel();
        orders.send(Order::Text("hi".into())).unwrap();
        let mut host = Pretend::default();
        let end = run_on(&address, Service::OpenAi, "key", "model", "", &json!({}), inbox, &mut host);
        assert_eq!(host.ended, ["Done"]);
        assert_eq!(end.unwrap_err(), "Disconnected. Try again.");
        server.join().unwrap();
    }
}
