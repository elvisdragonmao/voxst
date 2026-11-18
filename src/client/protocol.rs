use crate::game::NUM_BLOCKS;
use glam::{DVec3, IVec3};
use std::io::{self, Read};

pub(super) const HEADER: usize = 5;
pub(super) const MAX_PAYLOAD: usize = 256 * 1024;
pub(super) const NAME_LIMIT: usize = 24;
pub(super) const CHAT_LIMIT: usize = 256;
const WORLD_SIZE: usize = 64 * 32 * 64;
const VERSION: u16 = 1;

pub(super) fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub(super) fn is_text_char(c: char) -> bool {
    !c.is_control() && !matches!(c, '\u{2028}' | '\u{2029}')
}

fn valid_text(text: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&text.len()) && text.chars().all(is_text_char)
}

fn append_text(payload: &mut Vec<u8>, text: &str) {
    payload.extend_from_slice(&(text.len() as u16).to_be_bytes());
    payload.extend_from_slice(text.as_bytes());
}

pub(super) fn frame_size(header: &[u8]) -> io::Result<usize> {
    let payload = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
    if payload > MAX_PAYLOAD {
        return Err(invalid("TCP message exceeds the protocol limit"));
    }
    Ok(HEADER + payload)
}

fn frame(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(HEADER + payload.len());
    bytes.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    bytes.push(kind);
    bytes.extend_from_slice(payload);
    bytes
}

pub(super) fn hello(name: &str) -> io::Result<Vec<u8>> {
    if !valid_text(name, 1, NAME_LIMIT) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Player name must be 1–24 UTF-8 bytes with no control characters",
        ));
    }
    let mut payload = VERSION.to_be_bytes().to_vec();
    append_text(&mut payload, name);
    Ok(frame(0x01, &payload))
}

pub(super) fn chat(text: &str) -> io::Result<Vec<u8>> {
    if !valid_text(text, 1, CHAT_LIMIT) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Chat text must be 1–256 UTF-8 bytes with no control characters",
        ));
    }
    let mut payload = Vec::with_capacity(2 + text.len());
    append_text(&mut payload, text);
    Ok(frame(0x09, &payload))
}

pub(super) fn edit(
    id: u32,
    target: IVec3,
    material: Option<usize>,
    angles: Angles,
) -> Option<Vec<u8>> {
    if !world_contains(target) {
        return None;
    }
    let mut payload = Vec::with_capacity(16);
    payload.extend_from_slice(&id.to_be_bytes());
    payload.push(if material.is_some() { 1 } else { 2 });
    for coordinate in target.to_array() {
        payload.extend_from_slice(&(coordinate as i16).to_be_bytes());
    }
    payload.push(material.map_or(0, |idx| (idx + 1) as u8));
    payload.extend_from_slice(&angles.yaw.to_be_bytes());
    payload.extend_from_slice(&angles.pitch.to_be_bytes());
    Some(frame(0x06, &payload))
}

pub(super) fn input(token: [u8; 16], seq: u32, movement: u8, angles: Angles) -> [u8; 27] {
    let mut data = [0; 27];
    data[0] = VERSION as u8;
    data[1] = 1;
    data[2..18].copy_from_slice(&token);
    data[18..22].copy_from_slice(&seq.to_be_bytes());
    data[22] = movement;
    data[23..25].copy_from_slice(&angles.yaw.to_be_bytes());
    data[25..27].copy_from_slice(&angles.pitch.to_be_bytes());
    data
}

#[derive(Clone, Copy)]
pub(super) struct Angles {
    pub yaw: i16,
    pub pitch: i16,
}

impl Angles {
    pub fn from_camera(yaw: f64, pitch: f64) -> Self {
        Self {
            yaw: (((yaw * 100.0).round() + 18000.0).rem_euclid(36000.0) - 18000.0) as i16,
            pitch: (pitch.clamp(-89.0, 89.0) * 100.0).round() as i16,
        }
    }
}

pub(super) struct Welcome {
    pub player_id: u32,
    pub token: [u8; 16],
    pub udp_port: u16,
}

pub(super) struct Player {
    pub id: u32,
    pub position: DVec3,
    pub angles: Angles,
}

pub(super) enum Message {
    Welcome(Welcome),
    World {
        revision: u64,
        blocks: Vec<u8>,
    },
    Players {
        ack: u32,
        players: Vec<Player>,
    },
    EditResult {
        id: u32,
        code: u8,
        revision: u64,
    },
    Delta {
        revision: u64,
        position: IVec3,
        block: u8,
    },
    Chat {
        name: String,
        text: String,
    },
}

pub(super) fn read_blocking(mut source: impl Read) -> io::Result<Message> {
    let mut header = [0; HEADER];
    source.read_exact(&mut header)?;
    let mut payload = vec![0; frame_size(&header)? - HEADER];
    source.read_exact(&mut payload)?;
    decode(header[4], &payload)
}

pub(super) fn decode(kind: u8, payload: &[u8]) -> io::Result<Message> {
    let mut wire = Wire(payload);
    let message = match kind {
        0x02 => {
            let version = wire.u16()?;
            let player_id = wire.u32()?;
            let token = wire.array()?;
            let tick_hz = wire.u16()?;
            let udp_port = wire.u16()?;
            if version != VERSION || player_id == 0 || tick_hz != 20 || udp_port == 0 {
                return Err(invalid("Invalid WELCOME"));
            }
            Message::Welcome(Welcome {
                player_id,
                token,
                udp_port,
            })
        }
        0x03 => {
            let revision = u64::from_be_bytes(wire.array()?);
            if wire.0.len() != WORLD_SIZE || wire.0.iter().any(|&id| id as usize > NUM_BLOCKS) {
                return Err(invalid("Invalid WORLD_SNAPSHOT"));
            }
            return Ok(Message::World {
                revision,
                blocks: wire.0.to_vec(),
            });
        }
        0x04 => {
            let _tick = wire.u32()?;
            let ack = wire.u32()?;
            let size = wire.u16()? as usize;
            if !(1..=16).contains(&size) || wire.0.len() != size * 20 {
                return Err(invalid("Invalid PLAYER_STATE length"));
            }
            let mut players = Vec::with_capacity(size);
            let mut previous_id = 0;
            for _ in 0..size {
                let id = wire.u32()?;
                if id <= previous_id {
                    return Err(invalid("Invalid PLAYER_STATE ordering"));
                }
                previous_id = id;
                let position = DVec3::new(
                    i32::from_be_bytes(wire.array()?) as f64,
                    i32::from_be_bytes(wire.array()?) as f64,
                    i32::from_be_bytes(wire.array()?) as f64,
                ) / 1000.0;
                players.push(Player {
                    id,
                    position,
                    angles: wire.angles()?,
                });
            }
            Message::Players { ack, players }
        }
        0x07 => {
            let id = wire.u32()?;
            let code = wire.array::<1>()?[0];
            let revision = u64::from_be_bytes(wire.array()?);
            if id == 0 || code > 5 {
                return Err(invalid("Invalid EDIT_RESULT"));
            }
            Message::EditResult { id, code, revision }
        }
        0x08 => {
            let revision = u64::from_be_bytes(wire.array()?);
            let position = IVec3::new(wire.i16()?.into(), wire.i16()?.into(), wire.i16()?.into());
            let block = wire.array::<1>()?[0];
            if !world_contains(position) || block as usize > NUM_BLOCKS {
                return Err(invalid("Invalid BLOCK_DELTA"));
            }
            Message::Delta {
                revision,
                position,
                block,
            }
        }
        0x0a => {
            if wire.u32()? == 0 {
                return Err(invalid("Invalid chat player ID"));
            }
            let name = wire.text(1, NAME_LIMIT)?.to_owned();
            let text = wire.text(1, CHAT_LIMIT)?.to_owned();
            Message::Chat { name, text }
        }
        0x7f => {
            let code = wire.u16()?;
            let detail = wire.text(0, 128)?;
            wire.finish()?;
            return Err(io::Error::other(format!("Server error {code}: {detail}")));
        }
        _ => return Err(invalid("Unexpected TCP message type")),
    };
    wire.finish()?;
    Ok(message)
}

pub(super) fn block_position(index: usize) -> IVec3 {
    IVec3::new(
        (index % 64) as i32 - 32,
        (index / (64 * 64)) as i32 - 8,
        ((index / 64) % 64) as i32 - 32,
    )
}

fn world_contains(pos: IVec3) -> bool {
    (-32..=31).contains(&pos.x) && (-8..=23).contains(&pos.y) && (-32..=31).contains(&pos.z)
}

struct Wire<'a>(&'a [u8]);

impl<'a> Wire<'a> {
    fn take(&mut self, count: usize) -> io::Result<&'a [u8]> {
        let (head, tail) = self
            .0
            .split_at_checked(count)
            .ok_or_else(|| invalid("Truncated message"))?;
        self.0 = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        Ok(self.take(N)?.try_into().unwrap())
    }

    fn u16(&mut self) -> io::Result<u16> {
        Ok(u16::from_be_bytes(self.array()?))
    }

    fn i16(&mut self) -> io::Result<i16> {
        Ok(i16::from_be_bytes(self.array()?))
    }

    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_be_bytes(self.array()?))
    }

    fn angles(&mut self) -> io::Result<Angles> {
        let angles = Angles {
            yaw: self.i16()?,
            pitch: self.i16()?,
        };
        if !(-18000..18000).contains(&angles.yaw) || !(-8900..=8900).contains(&angles.pitch) {
            return Err(invalid("Invalid player angles"));
        }
        Ok(angles)
    }

    fn text(&mut self, min: usize, max: usize) -> io::Result<&'a str> {
        let length = self.u16()? as usize;
        let text = std::str::from_utf8(self.take(length)?).map_err(|_| invalid("Invalid UTF-8"))?;
        if !valid_text(text, min, max) {
            return Err(invalid("Invalid protocol text"));
        }
        Ok(text)
    }

    fn finish(&self) -> io::Result<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(invalid("Trailing bytes in TCP message"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_protocol_v1_vectors() {
        assert_eq!(hello("demo").unwrap(), b"\0\0\0\x08\x01\0\x01\0\x04demo");
        assert_eq!(
            chat("你好").unwrap(),
            [b"\0\0\0\x08\x09\0\x06".as_slice(), "你好".as_bytes()].concat()
        );
        let angles = Angles::from_camera(450.0, -12.5);
        let token = std::array::from_fn(|i| i as u8);
        assert_eq!(
            input(token, 42, 1, angles),
            [
                1, 1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 0, 0, 42, 1, 0x23,
                0x28, 0xfb, 0x1e,
            ]
        );
        assert_eq!(
            edit(
                1,
                IVec3::new(0, 3, 1),
                Some(0),
                Angles::from_camera(0.0, 0.0)
            )
            .unwrap(),
            b"\0\0\0\x10\x06\0\0\0\x01\x01\0\0\0\x03\0\x01\x01\0\0\0\0"
        );
    }

    #[test]
    fn rejects_invalid_server_payloads() {
        assert!(decode(0x03, &[0; 8]).is_err());
        assert!(decode(0x04, &[0; 10]).is_err());
        assert!(decode(0x0a, b"\0\0\0\x01\0\x01a\0\x01\x1b").is_err());
        assert!(frame_size(&[0, 4, 0, 1, 0]).is_err());
    }
}
