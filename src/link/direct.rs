// One authenticated Chrome socket, binary video only. Read each fragment into
// its final location and return the allocation only after the last Bytes drops.
use std::{
    io::{self, Cursor, Read, Write},
    sync::mpsc,
};
use tungstenite::{
    protocol::frame::{
        coding::{Control, Data, OpCode},
        FrameHeader,
    },
    Bytes, Message, WebSocket,
};

pub const MAX: usize = 3_110_416;
struct Packet(Vec<u8>, mpsc::SyncSender<Vec<u8>>);
impl Drop for Packet {
    fn drop(&mut self) {
        let _ = self.1.try_send(std::mem::take(&mut self.0));
    }
}
impl AsRef<[u8]> for Packet {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

pub fn receive<S: Read + Write>(ws: &mut WebSocket<S>, mut deliver: impl FnMut(Bytes) -> bool) {
    let (pool, free) = mpsc::sync_channel(2);
    loop {
        let mut buf = free.try_recv().unwrap_or_default();
        let Ok(n) = read_packet(ws, &mut buf) else {
            break;
        };
        buf.truncate(n);
        if !deliver(Bytes::from_owner(Packet(buf, pool.clone()))) {
            break;
        }
    }
}
fn unmask(buf: &mut [u8], mask: [u8; 4]) {
    let (words, tail) = buf.as_chunks_mut::<4>();
    let key = u32::from_ne_bytes(mask);
    for w in words {
        *w = (u32::from_ne_bytes(*w) ^ key).to_ne_bytes()
    }
    for (b, k) in tail.iter_mut().zip(mask) {
        *b ^= k
    }
}

fn read_packet<S: Read + Write>(ws: &mut WebSocket<S>, buf: &mut Vec<u8>) -> io::Result<usize> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let mut offset = 0;
    let mut expected = Data::Binary;
    loop {
        let mut header = [0; 14];
        ws.get_mut().read_exact(&mut header[..2])?;
        if header[1] & 128 == 0 {
            return Err(invalid());
        }
        let len = 6 + match header[1] & 127 {
            126 => 2,
            127 => 8,
            _ => 0,
        };
        ws.get_mut().read_exact(&mut header[2..len])?;
        let (h, n) = FrameHeader::parse(&mut Cursor::new(&header[..len]))
            .ok()
            .flatten()
            .ok_or_else(invalid)?;
        if h.rsv1 || h.rsv2 || h.rsv3 || n > MAX as u64 || h.len(n) != len {
            return Err(invalid());
        }
        let mask = h.mask.ok_or_else(invalid)?;
        let n = n as usize;
        match h.opcode {
            OpCode::Control(c) if h.is_final && n <= 125 => {
                let mut control = [0; 125];
                let payload = &mut control[..n];
                ws.get_mut().read_exact(payload)?;
                unmask(payload, mask);
                match c {
                    Control::Ping => ws
                        .send(Message::Pong(Bytes::copy_from_slice(payload)))
                        .map_err(|_| invalid())?,
                    Control::Pong => (),
                    Control::Close => {
                        let _ = ws.close(None);
                        return Err(io::ErrorKind::UnexpectedEof.into());
                    }
                    _ => return Err(invalid()),
                }
            }
            OpCode::Data(d) if d == expected && offset + n <= MAX => {
                let end = offset + n;
                if end > buf.len() {
                    buf.resize(end, 0)
                }
                ws.get_mut().read_exact(&mut buf[offset..end])?;
                unmask(&mut buf[offset..end], mask);
                if h.is_final {
                    return Ok(end);
                }
                expected = Data::Continue;
                offset = end;
            }
            _ => return Err(invalid()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tungstenite::protocol::Role;

    fn fragment(opcode: u8, payload: &[u8]) -> Vec<u8> {
        let mask = [23, 75, 201, 42];
        let mut bytes = vec![opcode];
        match payload.len() {
            n @ 0..=125 => bytes.push(128 + n as u8),
            n @ 126..=65535 => {
                bytes.push(254);
                bytes.extend((n as u16).to_be_bytes())
            }
            n => {
                bytes.push(255);
                bytes.extend((n as u64).to_be_bytes())
            }
        }
        bytes.extend(mask);
        bytes.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        bytes
    }

    fn socket(data: Vec<u8>) -> WebSocket<Cursor<Vec<u8>>> {
        WebSocket::from_raw_socket(Cursor::new(data), Role::Server, None)
    }

    #[test]
    fn fragmented_with_control_and_delayed_release() {
        let mut data = fragment(2, b"abc");
        data.extend(fragment(138, b"x"));
        data.extend(fragment(0, &[4; 129]));
        data.extend(fragment(128, &[8; 65537]));
        for i in 1..=6 {
            data.extend(fragment(130, &[i; 9]))
        }
        let mut held = None;
        let mut count = 0;
        receive(&mut socket(data), |b| {
            if count == 0 {
                held = Some(b)
            } else {
                assert_eq!(&b[..], &[count; 9]);
            }
            count += 1;
            true
        });
        assert_eq!(count, 7);
        let b = held.unwrap();
        assert_eq!(&b[..3], b"abc");
        assert_eq!(&b[3..132], &[4; 129]);
        assert_eq!(&b[132..], &[8; 65537]);
    }

    #[test]
    fn invalid_packets_never_delivered() {
        let mut oversized = fragment(2, &[1]);
        oversized.extend([128, 255]);
        oversized.extend((MAX as u64).to_be_bytes());
        oversized.extend([0; 4]);
        for data in [
            vec![130, 0],
            fragment(128, b"bad"),
            fragment(129, b"text"),
            fragment(194, b"rsv"),
            fragment(9, b"ping"),
            oversized,
            vec![130, 254, 0, 1, 0, 0, 0, 0, 1],
            vec![130, 130, 0, 0, 0, 0, 1],
        ] {
            receive(&mut socket(data), |_| panic!("invalid payload accepted"));
        }
    }
}
