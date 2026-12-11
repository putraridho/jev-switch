//! Just enough of a WebSocket client for the DevTools socket on 127.0.0.1: the opening
//! handshake, masked text frames out, text frames in (whole or in pieces), and pings answered.
//! No TLS, no extensions, nothing past what Chromium sends on its own debugging port.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// The writing half: sends text messages.
pub struct Sender(TcpStream);

/// The reading half: one text message at a time.
pub struct Receiver(BufReader<TcpStream>, TcpStream);

/// Opens `ws://127.0.0.1:<port><path>`.
pub fn connect(port: u16, path: &str) -> io::Result<(Sender, Receiver)> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: Zmxhc2hib2FyZC1wcmV2aWV3\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut status = String::new();
    reader.read_line(&mut status)?;
    if !status.contains(" 101 ") {
        return Err(io::Error::other(format!("no WebSocket: {}", status.trim())));
    }
    // The rest of the response's head, up to its empty line.
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
    }
    let pong = stream.try_clone()?;
    Ok((Sender(stream), Receiver(reader, pong)))
}

/// A client frame: FIN, `opcode`, masked with a fixed key (the server unmasks any key).
fn frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    const KEY: [u8; 4] = [0x37, 0xfa, 0x21, 0x3d];
    let mut out = Vec::with_capacity(payload.len() + 14);
    out.push(0x80 | opcode);
    match payload.len() {
        n if n < 126 => out.push(0x80 | n as u8),
        n if n <= 0xffff => {
            out.push(0x80 | 126);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            out.push(0x80 | 127);
            out.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    out.extend_from_slice(&KEY);
    out.extend(payload.iter().enumerate().map(|(i, b)| b ^ KEY[i % 4]));
    out
}

impl Sender {
    /// Sends one text message.
    pub fn send(&mut self, text: &str) -> io::Result<()> {
        self.0.write_all(&frame(0x1, text.as_bytes()))
    }

    /// Closes the socket.
    pub fn close(&mut self) {
        let _ = self.0.write_all(&frame(0x8, &[]));
        let _ = self.0.shutdown(std::net::Shutdown::Both);
    }
}

impl Receiver {
    /// The next text message; an error once the socket closed.
    pub fn next(&mut self) -> io::Result<String> {
        let mut message = Vec::new();
        loop {
            let mut head = [0u8; 2];
            self.0.read_exact(&mut head)?;
            let (fin, opcode) = (head[0] & 0x80 != 0, head[0] & 0x0f);
            let masked = head[1] & 0x80 != 0;
            let len = match head[1] & 0x7f {
                126 => {
                    let mut b = [0u8; 2];
                    self.0.read_exact(&mut b)?;
                    u64::from(u16::from_be_bytes(b))
                }
                127 => {
                    let mut b = [0u8; 8];
                    self.0.read_exact(&mut b)?;
                    u64::from_be_bytes(b)
                }
                n => u64::from(n),
            };
            if len > 256 * 1024 * 1024 {
                return Err(io::Error::other("frame too large"));
            }
            let mut key = [0u8; 4];
            if masked {
                self.0.read_exact(&mut key)?;
            }
            let mut payload = vec![0u8; len as usize];
            self.0.read_exact(&mut payload)?;
            if masked {
                payload.iter_mut().enumerate().for_each(|(i, b)| *b ^= key[i % 4]);
            }
            match opcode {
                0x8 => return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "closed")),
                0x9 => {
                    let _ = self.1.write_all(&frame(0xA, &payload));
                    continue;
                }
                0xA => continue,
                _ => message.extend_from_slice(&payload),
            }
            if fin {
                return String::from_utf8(message).map_err(io::Error::other);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_frames_are_masked_with_the_right_length() {
        let short = frame(0x1, b"hi");
        assert_eq!(&short[..2], &[0x81, 0x82]);
        assert_eq!(short.len(), 2 + 4 + 2);
        assert_eq!(short[6] ^ short[2], b'h');
        let mid = frame(0x1, &[0u8; 300]);
        assert_eq!(&mid[1..4], &[0x80 | 126, 0x01, 0x2c]);
        let long = frame(0x1, &[0u8; 70_000]);
        assert_eq!(long[1], 0x80 | 127);
        assert_eq!(u64::from_be_bytes(long[2..10].try_into().unwrap()), 70_000);
    }
}
