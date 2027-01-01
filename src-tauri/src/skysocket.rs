// The web socket both live conversations (Gemini and OpenAI) talk through.
// Not used by the engine yet. No proxy support yet.
#![allow(dead_code)] // nothing calls it yet

use serde_json::Value; // messages are JSON
use std::io::ErrorKind; // to tell "nothing yet" from a real failure
use std::net::{TcpStream, ToSocketAddrs}; // the plain connection underneath
use std::time::Duration; // time limits
use tungstenite::{client::IntoClientRequest, http::HeaderValue, Error, Message, WebSocket}; // the web socket rules
use tungstenite::stream::MaybeTlsStream; // plain or locked

const OPEN_WITHIN: Duration = Duration::from_secs(10); // opening may take this long
const LOOK_FOR: Duration = Duration::from_millis(50); // one read waits this long

/// Why the connection stopped.
#[derive(Debug, PartialEq)]
pub enum End {
    Refused(u16),        // the server said no with this number
    Closed(u16, String), // closed with this code and reason
    Failed(String),      // the network broke
}

pub struct Socket {
    ws: WebSocket<MaybeTlsStream<TcpStream>>, // the open connection
}

// Any other failure, as words.
fn failed(error: impl std::fmt::Display) -> End {
    End::Failed(error.to_string())
}

impl Socket {
    /// Open the connection. `headers` carry the key.
    pub fn open(address: &str, headers: &[(&'static str, &str)]) -> Result<Socket, End> {
        let mut request = address.into_client_request().map_err(failed)?; // the opening request
        for (name, value) in headers {
            request.headers_mut().insert(*name, HeaderValue::from_str(value).map_err(failed)?); // add each header
        }
        let host = request.uri().host().ok_or_else(|| failed("no host"))?.to_string(); // where to go
        let port = request.uri().port_u16().unwrap_or(if request.uri().scheme_str() == Some("ws") { 80 } else { 443 });
        let places = (host.as_str(), port).to_socket_addrs().map_err(failed)?; // look the name up
        let tcp = places.into_iter().find_map(|place| TcpStream::connect_timeout(&place, OPEN_WITHIN).ok()); // first that answers
        let tcp = tcp.ok_or_else(|| failed("could not connect"))?;
        tcp.set_read_timeout(Some(OPEN_WITHIN)).map_err(failed)?; // limit the opening
        tcp.set_write_timeout(Some(OPEN_WITHIN)).map_err(failed)?; // and every send
        let timer = tcp.try_clone().map_err(failed)?; // a second handle to change the limit later
        let ws = match tungstenite::client_tls(request, tcp) {
            Ok((ws, _)) => ws, // open
            Err(tungstenite::HandshakeError::Failure(Error::Http(answer))) => return Err(End::Refused(answer.status().as_u16())),
            Err(error) => return Err(failed(error)),
        };
        timer.set_read_timeout(Some(LOOK_FOR)).map_err(failed)?; // from now on reads are short
        Ok(Socket { ws })
    }

    /// Send one message.
    pub fn send(&mut self, message: &Value) -> Result<(), End> {
        self.ws.send(Message::text(message.to_string())).map_err(failed)
    }

    /// The next message, or None when nothing has arrived yet.
    pub fn poll(&mut self) -> Result<Option<String>, End> {
        match self.ws.read() {
            Ok(Message::Text(text)) => Ok(Some(text.to_string())), // words
            Ok(Message::Binary(bytes)) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())), // Google sends JSON as bytes
            Ok(Message::Close(frame)) => {
                let (code, reason) = frame.map(|f| (u16::from(f.code), f.reason.to_string())).unwrap_or((1005, String::new())); // 1005: no code given
                Err(End::Closed(code, reason))
            }
            Ok(_) => Ok(None), // pings are answered by the library
            Err(Error::Io(error)) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Ok(None), // nothing yet
            Err(error) => Err(failed(error)),
        }
    }

    /// Say goodbye.
    pub fn close(&mut self) {
        let _ = self.ws.close(None); // it may already be gone
        let _ = self.ws.flush(); // push the goodbye out
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn talks_to_a_server_on_this_pc() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); // any free port
        let address = format!("ws://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut ws = tungstenite::accept(listener.accept().unwrap().0).unwrap();
            let heard = ws.read().unwrap(); // one message
            ws.send(heard).unwrap(); // echoed
            ws.close(None).unwrap();
            while ws.read().is_ok() {} // finish closing
        });
        let mut socket = Socket::open(&address, &[]).unwrap();
        socket.send(&serde_json::json!({"a": 1})).unwrap();
        let mut heard = None;
        let end = loop {
            match socket.poll() {
                Ok(Some(text)) => heard = Some(text),
                Ok(None) => {}
                Err(end) => break end,
            }
        };
        assert_eq!(heard.as_deref(), Some(r#"{"a":1}"#));
        assert!(matches!(end, End::Closed(..)));
        drop(socket); // lets the server see the end
        server.join().unwrap();
    }
}
