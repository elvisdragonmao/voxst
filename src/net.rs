use glam::{DVec3, IVec3};
use std::{
    io::{self, BufRead, BufReader, Write},
    net::{SocketAddr, TcpStream, UdpSocket},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

pub const DEFAULT_PORT: u16 = 46000;

pub enum NetMsg {
    Welcome(u32, u16),
    Join(u32, String, usize),
    Set(IVec3, usize),
    Pos(u32, DVec3, f64, f64),
    Leave(u32),
    Chat(String, String),
    Disconnected,
}

struct ServerGuard {
    child: Child,
    shared: bool,
}

impl ServerGuard {
    fn spawn(listen_ip: &str, port: u16, world: &str) -> io::Result<(Self, TcpStream)> {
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
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut guard = Self {
            child,
            shared: listen_ip != "127.0.0.1" && listen_ip != "localhost",
        };
        let stdout = guard.child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(BufReader::new(stdout).lines().next());
        });
        let ready = rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| io::Error::other("Server startup timed out"))?
            .ok_or_else(|| io::Error::other("Cannot open world. Check save, lock or port."))??;
        let bound: u16 = ready
            .parse()
            .map_err(|_| io::Error::other("Invalid server port"))?;
        let stream = TcpStream::connect((
            if listen_ip == "0.0.0.0" {
                "127.0.0.1"
            } else {
                listen_ip
            },
            bound,
        ))?;
        Ok((guard, stream))
    }
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn spawn_reader(stream: TcpStream) -> Receiver<NetMsg> {
    let (tx, rx) = mpsc::sync_channel(8192);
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
                        && tx
                            .send(NetMsg::Join(
                                id,
                                crate::profile::display_name(player_name),
                                parts
                                    .next()
                                    .and_then(|s| s.parse().ok())
                                    .filter(|&i| (1..=8).contains(&i))
                                    .unwrap_or(id as usize % 8 + 1),
                            ))
                            .is_err()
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
                            .send(NetMsg::Chat(
                                crate::profile::display_name(name),
                                msg.to_string(),
                            ))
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
    server_guard: Option<ServerGuard>,
}

impl Drop for NetClient {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

impl NetClient {
    pub fn connect(
        server_ip: &str,
        port: u16,
        profile: &crate::profile::Profile,
        listen_ip: Option<&str>,
        world: &str,
    ) -> io::Result<Self> {
        let (target_ip, server_guard, stream) = if let Some(listen) = listen_ip {
            let (guard, s) = ServerGuard::spawn(listen, port, world)?;
            ("127.0.0.1".to_string(), Some(guard), s)
        } else {
            let addr = format!("{}:{}", server_ip, port);
            let (guard, s) = if server_ip == "127.0.0.1" || server_ip == "localhost" {
                match TcpStream::connect(&addr) {
                    Ok(s) => (None, s),
                    Err(_) => {
                        let (guard, s) = ServerGuard::spawn("127.0.0.1", port, world)?;
                        (Some(guard), s)
                    }
                }
            } else {
                (None, TcpStream::connect(&addr)?)
            };
            (server_ip.to_string(), guard, s)
        };

        Self::start(target_ip, server_guard, stream, profile)
    }

    pub fn host(profile: &crate::profile::Profile, shared: bool, world: &str) -> io::Result<Self> {
        let open = |ip, port| Self::connect("127.0.0.1", port, profile, Some(ip), world);
        if !shared {
            return open("127.0.0.1", 0);
        }
        if std::net::TcpListener::bind(("127.0.0.1", DEFAULT_PORT)).is_ok()
            && let Ok(net) = open("0.0.0.0", DEFAULT_PORT)
        {
            return Ok(net);
        }
        open("0.0.0.0", 0)
    }

    pub fn join(
        addr: std::net::SocketAddrV4,
        profile: &crate::profile::Profile,
    ) -> io::Result<Self> {
        let stream = TcpStream::connect_timeout(&addr.into(), Duration::from_secs(3))?;
        Self::start(addr.ip().to_string(), None, stream, profile)
    }

    fn start(
        target_ip: String,
        server_guard: Option<ServerGuard>,
        mut stream: TcpStream,
        profile: &crate::profile::Profile,
    ) -> io::Result<Self> {
        writeln!(stream, "HELLO {} {}", profile.name, profile.color)?;
        let udp = UdpSocket::bind("0.0.0.0:0")?;
        let rx = spawn_reader(stream.try_clone()?);

        let mut client = Self {
            server_ip: target_ip,
            stream,
            udp,
            rx,
            my_id: None,
            udp_connected: false,
            seq: 0,
            server_guard,
        };
        match client.rx.recv_timeout(Duration::from_secs(4)) {
            Ok(NetMsg::Welcome(id, port)) => client.welcome(id, port),
            _ => return Err(io::Error::other("No Voxst welcome. Check the IP and port.")),
        }
        Ok(client)
    }

    pub fn owns_server(&self) -> bool {
        self.server_guard.is_some()
    }

    pub fn address_label(&self) -> String {
        let Ok(peer) = self.stream.peer_addr() else {
            return "Offline".into();
        };
        if let Some(guard) = &self.server_guard {
            if !guard.shared {
                return format!("Private {peer}  /  Enable Listen at title");
            }
            if peer.ip().is_loopback() {
                let local = UdpSocket::bind("0.0.0.0:0").and_then(|s| {
                    s.connect("192.0.2.1:9")?;
                    s.local_addr()
                });
                return match local {
                    Ok(addr) => format!("Join  {}:{}", addr.ip(), peer.port()),
                    Err(_) => format!("LAN IP unavailable  /  port {}", peer.port()),
                };
            }
        }
        format!("Server  {peer}")
    }

    pub fn my_id(&self) -> Option<u32> {
        self.my_id
    }

    pub fn send_set(&mut self, pos: IVec3, blk: usize) -> bool {
        writeln!(self.stream, "SET {} {} {} {}", pos.x, pos.y, pos.z, blk).is_ok()
    }

    pub fn profile(&mut self, p: &crate::profile::Profile) -> io::Result<()> {
        writeln!(self.stream, "PROFILE {} {}", p.name, p.color)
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
        self.rx.try_recv()
    }

    fn welcome(&mut self, id: u32, port: u16) {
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
}
