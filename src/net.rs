use glam::{DVec3, IVec3};
use std::{
    io::{self, BufRead, BufReader, Write},
    net::{SocketAddr, TcpStream, UdpSocket},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

pub enum NetMsg {
    Welcome(u32, u16),
    Join(u32, String),
    Set(IVec3, usize),
    Pos(u32, DVec3, f64, f64),
    Leave(u32),
    Chat(String, String),
    Disconnected,
}

struct ServerGuard {
    child: Child,
}

impl ServerGuard {
    fn spawn(listen_ip: &str, port: u16, world: &str) -> io::Result<Self> {
        let child = Command::new(std::env::current_exe()?)
            .arg("--server-mode")
            .args([
                "--listen",
                listen_ip,
                "--port",
                &port.to_string(),
                "--world",
                world,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self { child })
    }
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn connect_with_retry(addr: &str, max_attempts: u32) -> io::Result<TcpStream> {
    let mut last_err = None;
    for _ in 0..max_attempts {
        match TcpStream::connect(addr) {
            Ok(s) => return Ok(s),
            Err(e) => {
                last_err = Some(e);
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
    Err(last_err.unwrap_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "connect failed")))
}

fn spawn_reader(stream: TcpStream) -> Receiver<NetMsg> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let reader = BufReader::new(stream);
        for line in reader.lines() {
            let line = match line {
                Ok(l) => l,
                Err(_) => break,
            };
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("WELCOME") => {
                    if let (Some(Ok(id)), Some(Ok(port))) =
                        (parts.next().map(str::parse), parts.next().map(str::parse))
                        && tx.send(NetMsg::Welcome(id, port)).is_err()
                    {
                        return;
                    }
                }
                Some("JOIN") => {
                    if let (Some(Ok(id)), Some(player_name)) =
                        (parts.next().map(str::parse), parts.next())
                        && tx.send(NetMsg::Join(id, player_name.to_string())).is_err()
                    {
                        return;
                    }
                }
                Some("SET") => {
                    if let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z)), Some(Ok(blk))) = (
                        parts.next().map(str::parse),
                        parts.next().map(str::parse),
                        parts.next().map(str::parse),
                        parts.next().map(str::parse),
                    ) && tx.send(NetMsg::Set(IVec3::new(x, y, z), blk)).is_err()
                    {
                        return;
                    }
                }
                Some("POS") => {
                    if let (
                        Some(Ok(id)),
                        Some(Ok(x)),
                        Some(Ok(y)),
                        Some(Ok(z)),
                        Some(Ok(yaw)),
                        Some(Ok(pitch)),
                    ) = (
                        parts.next().map(str::parse),
                        parts.next().map(str::parse),
                        parts.next().map(str::parse),
                        parts.next().map(str::parse),
                        parts.next().map(str::parse),
                        parts.next().map(str::parse),
                    ) && tx
                        .send(NetMsg::Pos(id, DVec3::new(x, y, z), yaw, pitch))
                        .is_err()
                    {
                        return;
                    }
                }
                Some("LEAVE") => {
                    if let Some(Ok(id)) = parts.next().map(str::parse)
                        && tx.send(NetMsg::Leave(id)).is_err()
                    {
                        return;
                    }
                }
                Some("CHAT") => {
                    if let Some((_, rest)) = line.split_once(' ')
                        && let Some((name, msg)) = rest.split_once(' ')
                        && tx
                            .send(NetMsg::Chat(name.to_string(), msg.to_string()))
                            .is_err()
                    {
                        return;
                    }
                }
                _ => {}
            }
        }
        let _ = tx.send(NetMsg::Disconnected);
    });
    rx
}

pub struct NetClient {
    server_ip: String,
    stream: TcpStream,
    udp: UdpSocket,
    rx: Receiver<NetMsg>,
    my_id: Option<u32>,
    udp_connected: bool,
    seq: u32,
    _server_guard: Option<ServerGuard>,
}

impl NetClient {
    pub fn connect(
        server_ip: &str,
        port: u16,
        name: &str,
        listen_ip: Option<&str>,
        world: &str,
    ) -> io::Result<Self> {
        let (target_ip, server_guard, mut stream) = if let Some(listen) = listen_ip {
            let guard = ServerGuard::spawn(listen, port, world)?;
            let connect_addr = format!("127.0.0.1:{}", port);
            let s = connect_with_retry(&connect_addr, 20)?;
            ("127.0.0.1".to_string(), Some(guard), s)
        } else {
            let addr = format!("{}:{}", server_ip, port);
            let (guard, s) = if server_ip == "127.0.0.1" || server_ip == "localhost" {
                match TcpStream::connect(&addr) {
                    Ok(s) => (None, s),
                    Err(_) => {
                        let guard = ServerGuard::spawn("127.0.0.1", port, world)?;
                        let s = connect_with_retry(&addr, 20)?;
                        (Some(guard), s)
                    }
                }
            } else {
                (None, TcpStream::connect(&addr)?)
            };
            (server_ip.to_string(), guard, s)
        };

        writeln!(stream, "HELLO {}", name)?;
        let udp = UdpSocket::bind("0.0.0.0:0")?;
        let rx = spawn_reader(stream.try_clone()?);

        Ok(Self {
            server_ip: target_ip,
            stream,
            udp,
            rx,
            my_id: None,
            udp_connected: false,
            seq: 0,
            _server_guard: server_guard,
        })
    }

    pub fn my_id(&self) -> Option<u32> {
        self.my_id
    }

    pub fn send_set(&mut self, pos: IVec3, blk: usize) -> bool {
        writeln!(self.stream, "SET {} {} {} {}", pos.x, pos.y, pos.z, blk).is_ok()
    }

    pub fn send_chat(&mut self, msg: &str) -> bool {
        writeln!(self.stream, "CHAT {}", msg).is_ok()
    }

    pub fn send_input(&mut self, move_mask: u8, yaw: f64, pitch: f64) {
        if let Some(id) = self.my_id
            && self.udp_connected
        {
            self.seq = self.seq.wrapping_add(1);
            let pkt = format!(
                "INPUT {} {} {} {:.2} {:.2}\n",
                id, self.seq, move_mask, yaw, pitch
            );
            let _ = self.udp.send(pkt.as_bytes());
        }
    }

    pub fn try_recv(&mut self) -> Result<NetMsg, TryRecvError> {
        let msg = self.rx.try_recv()?;
        if let NetMsg::Welcome(id, port) = msg {
            self.my_id = Some(id);
            let addr = self
                .stream
                .peer_addr()
                .map(|peer| SocketAddr::new(peer.ip(), port));
            self.udp_connected = match addr {
                Ok(a) => self.udp.connect(a).is_ok(),
                Err(_) => self.udp.connect((self.server_ip.as_str(), port)).is_ok(),
            };
        }
        Ok(msg)
    }
}
