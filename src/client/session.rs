use super::protocol::{self, Angles, Message, Player};
use crate::game::{Block, Camera, Scene};
use glam::{DVec3, IVec3};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpStream, ToSocketAddrs, UdpSocket},
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(5);
const SEND_INTERVAL: Duration = Duration::from_millis(34);
const QUEUE_LIMIT: usize = 64 * 1024;
const HISTORY_LIMIT: usize = 4;

pub(super) struct Session {
    tcp: TcpStream,
    udp: UdpSocket,
    token: [u8; 16],
    id: u32,
    seq: u32,
    next_udp: Instant,
    edit_id: u32,
    world_rev: u64,
    players: Vec<Player>,
    receive: Vec<u8>,
    send: VecDeque<u8>,
    pub scene: Scene,
    pub history: VecDeque<String>,
    pub status: String,
}

#[derive(PartialEq, Eq)]
pub(super) enum Sync {
    Ready,
    Reconnect,
}

impl Session {
    pub fn connect(address: &str, name: &str, camera: &mut Camera) -> io::Result<Self> {
        let hello = protocol::hello(name)?;
        let mut tcp = connect_tcp(address)?;
        tcp.set_read_timeout(Some(TIMEOUT))?;
        tcp.set_write_timeout(Some(TIMEOUT))?;
        tcp.set_nodelay(true)?;
        tcp.write_all(&hello)?;

        let Message::Welcome(welcome) = protocol::read_blocking(&tcp)? else {
            return Err(protocol::invalid("Expected WELCOME"));
        };
        let Message::World { revision, blocks } = protocol::read_blocking(&tcp)? else {
            return Err(protocol::invalid("Expected WORLD_SNAPSHOT"));
        };
        let Message::Players { ack: 0, players } = protocol::read_blocking(&tcp)? else {
            return Err(protocol::invalid("Expected initial PLAYER_STATE"));
        };
        let local = find_player(&players, welcome.player_id)?;
        camera.pos = local.position;
        camera.yaw = f64::from(local.angles.yaw) / 100.0;
        camera.pitch = f64::from(local.angles.pitch) / 100.0;

        let mut scene = Scene::empty();
        for (index, block) in blocks
            .into_iter()
            .enumerate()
            .filter(|(_, block)| *block != 0)
        {
            scene.set(Block::new(
                usize::from(block - 1),
                protocol::block_position(index),
            ));
        }

        let mut udp_peer = tcp.peer_addr()?;
        udp_peer.set_port(welcome.udp_port);
        let udp = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        udp.connect(udp_peer)?;
        udp.set_nonblocking(true)?;
        tcp.set_read_timeout(None)?;
        tcp.set_write_timeout(None)?;
        tcp.set_nonblocking(true)?;

        Ok(Self {
            tcp,
            udp,
            token: welcome.token,
            id: welcome.player_id,
            seq: 0,
            next_udp: Instant::now(),
            edit_id: 0,
            world_rev: revision,
            players,
            receive: Vec::new(),
            send: VecDeque::new(),
            scene,
            history: VecDeque::new(),
            status: format!("Joined as {name}"),
        })
    }

    pub fn poll(&mut self, camera: &mut Camera) -> io::Result<Sync> {
        let mut reads = 0;
        for _ in 0..64 {
            if let Some(message) = receive_frame(&mut self.receive)? {
                if self.apply(message, camera)? == Sync::Reconnect {
                    return Ok(Sync::Reconnect);
                }
                continue;
            }
            if reads == 8 {
                break;
            }
            let mut chunk = [0; 8192];
            match self.tcp.read(&mut chunk) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "Server disconnected",
                    ));
                }
                Ok(count) => self.receive.extend_from_slice(&chunk[..count]),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
            reads += 1;
        }
        Ok(Sync::Ready)
    }

    fn apply(&mut self, message: Message, camera: &mut Camera) -> io::Result<Sync> {
        match message {
            Message::Players { ack, players } => {
                if ack > self.seq {
                    return Err(protocol::invalid("Server acknowledged unsent input"));
                }
                camera.pos = find_player(&players, self.id)?.position;
                self.players = players;
            }
            Message::Delta {
                revision,
                position,
                block,
            } => {
                if self.world_rev.checked_add(1) != Some(revision) {
                    return Ok(Sync::Reconnect);
                }
                apply_block(&mut self.scene, position, block);
                self.world_rev = revision;
            }
            Message::EditResult { id, code, revision } => {
                if id > self.edit_id || revision != self.world_rev {
                    return Err(protocol::invalid("Invalid edit confirmation"));
                }
                self.status = match code {
                    0 => format!("Edit confirmed (world {revision})"),
                    1 => "Invalid block edit".into(),
                    2 => "No block within range from the server position".into(),
                    3 => "Your aim or the block changed; try again".into(),
                    4 => "That space is occupied".into(),
                    _ => "World revision limit reached".into(),
                };
            }
            Message::Chat { name, text } => {
                if self.history.len() == HISTORY_LIMIT {
                    self.history.pop_front();
                }
                self.history.push_back(format!("{name}: {text}"));
            }
            _ => {
                return Err(protocol::invalid(
                    "Unexpected initialization message during play",
                ));
            }
        }
        Ok(Sync::Ready)
    }

    pub fn input(&mut self, now: Instant, movement: u8, camera: &Camera) -> io::Result<()> {
        if now < self.next_udp {
            return Ok(());
        }
        self.next_udp = now + SEND_INTERVAL;
        let seq = next_sequence(self.seq)?;
        let data = protocol::input(
            self.token,
            seq,
            movement,
            Angles::from_camera(camera.yaw, camera.pitch),
        );
        match self.udp.send(&data) {
            Ok(count) if count == data.len() => self.seq = seq,
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "Incomplete UDP datagram",
                ));
            }
            Err(error) if temporary(&error) => (),
            Err(error) => return Err(error),
        }
        Ok(())
    }

    pub fn edit(
        &mut self,
        target: IVec3,
        material: Option<usize>,
        camera: &Camera,
    ) -> io::Result<()> {
        let id = next_sequence(self.edit_id)?;
        let angles = Angles::from_camera(camera.yaw, camera.pitch);
        let Some(message) = protocol::edit(id, target, material, angles) else {
            self.status = "Target is outside the world".into();
            return Ok(());
        };
        self.enqueue(message)?;
        self.edit_id = id;
        self.status = "Waiting for edit confirmation".into();
        Ok(())
    }

    pub fn chat(&mut self, text: &str) -> io::Result<()> {
        self.enqueue(protocol::chat(text)?)
    }

    fn enqueue(&mut self, message: Vec<u8>) -> io::Result<()> {
        if self.send.len() + message.len() > QUEUE_LIMIT {
            return Err(io::Error::other("TCP send queue is full"));
        }
        self.send.extend(message);
        Ok(())
    }

    pub fn flush(&mut self) -> io::Result<()> {
        while !self.send.is_empty() {
            match self.tcp.write(self.send.as_slices().0) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::WriteZero,
                        "TCP connection closed",
                    ));
                }
                Ok(count) => {
                    self.send.drain(..count);
                }
                Err(error) if temporary(&error) => break,
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    pub fn remote_positions(&self) -> impl Iterator<Item = DVec3> + '_ {
        self.players
            .iter()
            .filter(|player| player.id != self.id)
            .map(|player| player.position)
    }

    pub fn hud(&self, selected: usize) -> String {
        format!(
            "Players {} | World r{} | Block {} | T chat | P reconnect",
            self.players.len(),
            self.world_rev,
            selected + 1,
        )
    }
}

fn find_player(players: &[Player], id: u32) -> io::Result<&Player> {
    players
        .iter()
        .find(|player| player.id == id)
        .ok_or_else(|| protocol::invalid("Local player is missing from PLAYER_STATE"))
}

fn connect_tcp(address: &str) -> io::Result<TcpStream> {
    let mut failure = io::Error::new(io::ErrorKind::AddrNotAvailable, "No IPv4 server address");
    for address in address.to_socket_addrs()?.filter(|addr| addr.is_ipv4()) {
        match TcpStream::connect_timeout(&address, TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(error) => failure = error,
        }
    }
    Err(failure)
}

fn apply_block(scene: &mut Scene, position: IVec3, id: u8) {
    if id == 0 {
        scene.remove(position);
    } else {
        scene.set(Block::new(usize::from(id - 1), position));
    }
}

fn receive_frame(buffer: &mut Vec<u8>) -> io::Result<Option<Message>> {
    if buffer.len() < protocol::HEADER {
        return Ok(None);
    }
    let length = protocol::frame_size(buffer)?;
    if buffer.len() < length {
        return Ok(None);
    }
    let message = protocol::decode(buffer[4], &buffer[protocol::HEADER..length])?;
    buffer.drain(..length);
    Ok(Some(message))
}

fn next_sequence(current: u32) -> io::Result<u32> {
    current
        .checked_add(1)
        .ok_or_else(|| io::Error::other("Session sequence limit reached; reconnect"))
}

fn temporary(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retains_partial_frames_and_consumes_all_complete_frames() {
        let chat = b"\0\0\0\x0b\x0a\0\0\0\x01\0\x01a\0\x02hi";
        let mut pending = chat[..3].to_vec();
        assert!(receive_frame(&mut pending).unwrap().is_none());
        pending.extend_from_slice(&chat[3..8]);
        assert!(receive_frame(&mut pending).unwrap().is_none());
        pending.extend_from_slice(&chat[8..]);
        pending.extend_from_slice(chat);
        for _ in 0..2 {
            assert!(
                matches!(receive_frame(&mut pending).unwrap(), Some(Message::Chat { name, text }) if name == "a" && text == "hi")
            );
        }
        assert!(pending.is_empty());
    }
}
