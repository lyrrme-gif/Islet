// Discord voice pill, part 1 (step J2): the "frame codec". Discord's desktop app talks to other programs on this PC through a local pipe. Every message on that pipe is one FRAME: 4 bytes "what kind of message" (the opcode), 4 bytes "how long is the text", then the text itself (JSON). This file only turns frames into bytes and bytes back into frames. It does no network and no pipe work yet (that is step J3), so it can be tested alone.
// The module is not used by the rest of the program yet, so Rust would warn "never used" for everything: this line silences that until step J3 connects it.
#![allow(dead_code)]

// The kinds of message (opcodes) Discord's pipe knows. HANDSHAKE is the first message we send ("hello, this is my application id").
pub const OP_HANDSHAKE: u32 = 0;
// A normal message: a command we send, or an answer / event Discord sends.
pub const OP_FRAME: u32 = 1;
// Discord closes the connection (it sends this with a reason).
pub const OP_CLOSE: u32 = 2;
// Discord asks "are you alive?" ...
pub const OP_PING: u32 = 3;
// ... and we answer with the same text.
pub const OP_PONG: u32 = 4;

// The biggest text we accept in one frame (1 MB). A broken or hostile length number can then never make us reserve gigabytes of memory.
const MAX_PAYLOAD: usize = 1024 * 1024;

// Build the bytes of one frame: opcode, length, text.
pub fn encode_frame(op: u32, json: &str) -> Vec<u8> {
    // The text as raw bytes (UTF-8).
    let body = json.as_bytes();
    // A box for the answer, with room reserved for the 8 header bytes plus the text.
    let mut out = Vec::with_capacity(8 + body.len());
    // First 4 bytes: the opcode, "little endian" (the smallest byte first, the way Windows and Discord write numbers).
    out.extend_from_slice(&op.to_le_bytes());
    // Next 4 bytes: how many bytes of text follow, written the same way.
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    // Then the text itself.
    out.extend_from_slice(body);
    // Hand the finished bytes back.
    out
}

// What decoding one frame can answer.
#[derive(Debug, PartialEq)]
pub enum Decoded {
    // Not enough bytes yet (the rest of the frame is still on its way): read more from the pipe and try again.
    NeedMore,
    // The length number is absurd (bigger than MAX_PAYLOAD): the connection is broken, drop it.
    TooBig,
    // A whole frame: its opcode, its text, and how many bytes of the buffer it used (so the caller can throw those away and look for the next frame).
    Frame { op: u32, json: String, used: usize },
}

// Try to read ONE frame from the start of "buf" (the bytes received so far).
pub fn decode_frame(buf: &[u8]) -> Decoded {
    // The header is 8 bytes. With fewer, we cannot even know the length yet.
    if buf.len() < 8 {
        return Decoded::NeedMore;
    }
    // The first 4 bytes are the opcode (copied into a small array, then read as a number).
    let op = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    // The next 4 bytes are the length of the text.
    let len = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]) as usize;
    // A length bigger than our limit means something is wrong: refuse it.
    if len > MAX_PAYLOAD {
        return Decoded::TooBig;
    }
    // The whole frame is the 8 header bytes plus the text. If the buffer is shorter, wait for more bytes.
    if buf.len() < 8 + len {
        return Decoded::NeedMore;
    }
    // Cut the text out and turn it into a String. "lossy" means a broken character becomes a "?" sign instead of an error, so one odd byte never kills the connection.
    let json = String::from_utf8_lossy(&buf[8..8 + len]).into_owned();
    // Give back the frame and how many bytes it used.
    Decoded::Frame { op, json, used: 8 + len }
}

// The tests: run them with "cargo test" in src-tauri. They only exist while testing, not in the finished program.
#[cfg(test)]
mod tests {
    // Use everything from the file above.
    use super::*;

    // A frame we encode must decode back to the same opcode and text.
    #[test]
    fn round_trip() {
        // A small message like the real handshake.
        let bytes = encode_frame(OP_HANDSHAKE, r#"{"v":1,"client_id":"123"}"#);
        // The header is 8 bytes, the text is 25 bytes long.
        assert_eq!(bytes.len(), 8 + 25);
        // Decoding gives the same opcode and text back, and uses all bytes.
        assert_eq!(decode_frame(&bytes), Decoded::Frame { op: OP_HANDSHAKE, json: r#"{"v":1,"client_id":"123"}"#.to_string(), used: bytes.len() });
    }

    // The bytes must be exactly what Discord expects: opcode 1 and length 2, little endian, then "{}".
    #[test]
    fn exact_bytes() {
        // Encode an empty JSON object as a normal frame.
        let bytes = encode_frame(OP_FRAME, "{}");
        // 1,0,0,0 = opcode 1; 2,0,0,0 = length 2; then the two characters.
        assert_eq!(bytes, vec![1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
    }

    // Half a frame must say "wait", never crash or return rubbish.
    #[test]
    fn needs_more() {
        // Fewer than 8 bytes: no header yet.
        assert_eq!(decode_frame(&[1, 0, 0]), Decoded::NeedMore);
        // A full header that promises 5 bytes of text, but only 2 arrived.
        assert_eq!(decode_frame(&[1, 0, 0, 0, 5, 0, 0, 0, b'a', b'b']), Decoded::NeedMore);
    }

    // Two frames glued together (this happens on a pipe): decoding takes the first and says how far it got, so the caller can decode the second.
    #[test]
    fn two_frames_in_one_buffer() {
        // First frame.
        let mut buf = encode_frame(OP_FRAME, "{\"a\":1}");
        // Second frame glued behind it.
        buf.extend(encode_frame(OP_PING, "{}"));
        // The first one comes out alone.
        let first = decode_frame(&buf);
        // It used exactly its own bytes (8 header + 7 text = 15).
        assert_eq!(first, Decoded::Frame { op: OP_FRAME, json: "{\"a\":1}".to_string(), used: 15 });
        // Decoding what is left gives the second frame.
        assert_eq!(decode_frame(&buf[15..]), Decoded::Frame { op: OP_PING, json: "{}".to_string(), used: 10 });
    }

    // A crazy length number is refused instead of waiting for gigabytes.
    #[test]
    fn too_big() {
        // Opcode 1, length 0xFFFFFFFF.
        assert_eq!(decode_frame(&[1, 0, 0, 0, 255, 255, 255, 255]), Decoded::TooBig);
    }
}
