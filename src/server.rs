use crate::game::{Block, Scene};
use glam::{DVec3, IVec3};
use log::{info, warn};
use mlua::Lua;
use std::{
    cell::RefCell,
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    net::{TcpListener, TcpStream, UdpSocket},
    path::Path,
    rc::Rc,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const TICK_MS: u64 = 20;
const INPUT_TIMEOUT: Duration = Duration::from_millis(250);
const MIN_BOUND: IVec3 = IVec3::new(-32, -8, -32);
const MAX_BOUND: IVec3 = IVec3::new(31, 23, 31);

enum ClientEvent {
    Line(usize, String),
    Disconnected(usize),
}

fn in_bounds(pos: IVec3) -> bool {
    pos.cmpge(MIN_BOUND).all() && pos.cmple(MAX_BOUND).all()
}

fn load_world(path: &Path, scene: &mut Scene) -> Result<File, Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    if !path.exists() {
        let mut f = File::create_new(path)?;
        f.write_all(include_bytes!("../world/flat.lua"))?;
        f.flush()?;
    }

    let file = OpenOptions::new().append(true).open(path)?;
    file.try_lock()
        .map_err(|e| io::Error::other(format!("Cannot lock {}: {e}", path.display())))?;
    let script = fs::read_to_string(path)?;
    let lua = Lua::new();
    let changes = Rc::new(RefCell::new(Vec::<(IVec3, usize)>::new()));

    {
        let changes_ref = changes.clone();
        let set_fn = lua.create_function(move |_, (x, y, z, blk): (i32, i32, i32, usize)| {
            let pos = IVec3::new(x, y, z);
            if in_bounds(pos) && blk <= 4 {
                changes_ref.borrow_mut().push((pos, blk));
            }
            Ok(())
        })?;
        lua.globals().set("set", set_fn)?;
    }

    lua.load(&script).exec()?;
    drop(lua);

    let applied = match Rc::try_unwrap(changes) {
        Ok(cell) => cell.into_inner(),
        Err(rc) => rc.borrow().clone(),
    };

    for (pos, blk) in applied {
        if blk == 0 {
            scene.remove(pos);
        } else {
            scene.try_insert(Block::new(blk - 1, pos));
        }
    }

    Ok(file)
}

fn append_set(file: &mut File, x: i32, y: i32, z: i32, blk: usize) -> io::Result<()> {
    writeln!(file, "set({x}, {y}, {z}, {blk})")?;
    file.flush()
}

fn is_blocked(scene: &Scene, pos: DVec3) -> bool {
    let top_pos = pos.floor().as_ivec3();
    let bottom_pos = top_pos - IVec3::Y;
    !in_bounds(top_pos)
        || !in_bounds(bottom_pos)
        || scene.exists(top_pos)
        || scene.exists(bottom_pos)
}

struct Player {
    stream: TcpStream,
    active: bool,
    dead: bool,
    id: u32,
    seq: u32,
    name: String,
    color: usize,
    pos: DVec3,
    yaw: f64,
    pitch: f64,
    move_mask: u8,
    last_udp: Instant,
}

impl Player {
    fn new(stream: TcpStream, slot: usize) -> Self {
        Self {
            stream,
            active: false,
            dead: false,
            id: 0,
            seq: 0,
            name: String::new(),
            color: 0,
            pos: DVec3::new(slot as f64, 3.0, 5.0),
            yaw: 0.0,
            pitch: 0.0,
            move_mask: 0,
            last_udp: Instant::now() - INPUT_TIMEOUT,
        }
    }

    fn send(&mut self, msg: &str) {
        if self.dead {
            return;
        }
        if self.stream.write_all(msg.as_bytes()).is_err() {
            self.dead = true;
        }
    }

    fn step_move(&mut self, scene: &Scene) {
        let fwd = ((self.move_mask & 1) as i32) - (((self.move_mask >> 1) & 1) as i32);
        let right = (((self.move_mask >> 3) & 1) as i32) - (((self.move_mask >> 2) & 1) as i32);
        let up = (((self.move_mask >> 4) & 1) as i32) - (((self.move_mask >> 5) & 1) as i32);
        let m2 = fwd * fwd + right * right + up * up;
        if m2 == 0 {
            return;
        }

        let yaw = self.yaw.to_radians();
        let move_dir = DVec3::new(-yaw.sin(), 0.0, -yaw.cos());
        let move_right = DVec3::new(yaw.cos(), 0.0, -yaw.sin());
        let diff = (move_dir * fwd as f64 + move_right * right as f64 + DVec3::Y * up as f64)
            * (0.20 / (m2 as f64).sqrt());

        if is_blocked(scene, self.pos) {
            self.pos += diff;
            return;
        }

        for axis in 0..3 {
            let mut temp = self.pos;
            temp[axis] += diff[axis];
            if !is_blocked(scene, temp) {
                self.pos = temp;
            }
        }
    }
}

fn broadcast(players: &mut HashMap<usize, Player>, msg: &str, skip: Option<usize>) {
    for (&slot, p) in players.iter_mut() {
        if p.active && !p.dead && Some(slot) != skip {
            p.send(msg);
        }
    }
}

pub fn run(
    listen: &str,
    port: u16,
    world: &Path,
    report_port: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let mut scene = Scene::new();
    let world = crate::world::prepare(world)?;
    let mut save_file = load_world(&world, &mut scene)?;
    info!("loaded world from {}", world.display());

    let listener = TcpListener::bind((listen, port))?;
    let port = listener.local_addr()?.port();
    listener.set_nonblocking(true)?;
    let udp = UdpSocket::bind((listen, port))?;
    udp.set_nonblocking(true)?;

    if report_port {
        println!("{port}");
    }
    info!("server started on {} (TCP/UDP {})", listen, port);

    let (tx, rx) = mpsc::channel::<ClientEvent>();
    let mut players: HashMap<usize, Player> = HashMap::new();
    let mut next_slot = 0usize;
    let mut next_id = 0u32;
    let mut next_tick = Instant::now() + Duration::from_millis(TICK_MS);
    let mut udp_buf = [0u8; 256];

    loop {
        while let Ok((stream, addr)) = listener.accept() {
            let slot = next_slot;
            next_slot += 1;
            info!("tcp connection accepted: slot={slot} addr={addr}");
            // macOS inherits nonblocking mode from the listener. The reader
            // thread expects read_line to wait between client messages.
            stream.set_nonblocking(false)?;
            stream.set_write_timeout(Some(Duration::from_secs(2)))?;
            let reader_stream = stream.try_clone()?;
            let spawn = (0..16)
                .find(|&x| {
                    !players
                        .values()
                        .any(|p| p.pos.x.floor() == x as f64 && p.pos.z.floor() == 5.0)
                })
                .unwrap_or(0);
            players.insert(slot, Player::new(stream, spawn));

            let tx = tx.clone();
            thread::spawn(move || {
                let mut reader = BufReader::new(reader_stream);
                let mut line = String::new();
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            let trimmed = line.trim_end_matches(&['\r', '\n'][..]).to_string();
                            if tx.send(ClientEvent::Line(slot, trimmed)).is_err() {
                                return;
                            }
                        }
                    }
                }
                let _ = tx.send(ClientEvent::Disconnected(slot));
            });
        }

        while let Ok((n, _)) = udp.recv_from(&mut udp_buf) {
            if let Ok(line) = std::str::from_utf8(&udp_buf[..n]) {
                let mut parts = line.split_whitespace();
                if parts.next() == Some("INPUT")
                    && let (
                        Some(Ok(id)),
                        Some(Ok(seq)),
                        Some(Ok(mv)),
                        Some(Ok(yaw)),
                        Some(Ok(pitch)),
                    ) = (
                        parts.next().map(str::parse::<u32>),
                        parts.next().map(str::parse::<u32>),
                        parts.next().map(str::parse::<u8>),
                        parts.next().map(str::parse::<f64>),
                        parts.next().map(str::parse::<f64>),
                    )
                    && mv & !0x3f == 0
                {
                    for p in players.values_mut() {
                        if p.active && !p.dead && p.id == id && seq > p.seq {
                            p.seq = seq;
                            p.move_mask = mv;
                            p.yaw = yaw;
                            p.pitch = pitch;
                            p.last_udp = Instant::now();
                            break;
                        }
                    }
                }
            }
        }

        let mut outgoing = Vec::new();
        let mut new_joins = Vec::new();

        while let Ok(ev) = rx.try_recv() {
            match ev {
                ClientEvent::Disconnected(slot) => {
                    if let Some(p) = players.get_mut(&slot) {
                        p.dead = true;
                    }
                }
                ClientEvent::Line(slot, line) => {
                    let Some(p) = players.get(&slot) else {
                        continue;
                    };
                    let joining = !p.active;
                    let prefix = if joining { "HELLO " } else { "PROFILE " };
                    if let Some(fields) = line.strip_prefix(prefix) {
                        let profile = crate::profile::Profile::parse(fields);
                        let color = crate::profile::allocate(
                            profile.color,
                            players
                                .iter()
                                .filter(|(s, other)| **s != slot && other.active && !other.dead)
                                .map(|(_, other)| other.color),
                        );
                        let p = players.get_mut(&slot).unwrap();
                        p.name = profile.name;
                        p.color = color;
                        if joining {
                            next_id += 1;
                            p.id = next_id;
                            p.active = true;
                            info!("player joined: id={} name={} slot={slot}", p.id, p.name);
                            new_joins.push((slot, p.id, p.name.clone(), color));
                        } else {
                            outgoing.push((None, format!("JOIN {} {} {color}\n", p.id, p.name)));
                        }
                    } else if joining {
                        players.get_mut(&slot).unwrap().dead = true;
                    } else if let Some(rest) = line.strip_prefix("SET ") {
                        let mut parts = rest.split_whitespace();
                        if let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z)), Some(Ok(blk))) = (
                            parts.next().map(str::parse::<i32>),
                            parts.next().map(str::parse::<i32>),
                            parts.next().map(str::parse::<i32>),
                            parts.next().map(str::parse::<usize>),
                        ) {
                            let pos = IVec3::new(x, y, z);
                            if in_bounds(pos) && blk <= 4 && scene.exists(pos) == (blk == 0) {
                                if let Err(e) = append_set(&mut save_file, x, y, z, blk) {
                                    warn!("failed to append world save: {e}");
                                    continue;
                                }
                                if blk == 0 {
                                    scene.remove(pos);
                                } else {
                                    scene.try_insert(Block::new(blk - 1, pos));
                                }
                                outgoing.push((None, format!("SET {x} {y} {z} {blk}\n")));
                            }
                        }
                    } else if let Some(msg) = line.strip_prefix("CHAT ")
                        && !msg.is_empty()
                    {
                        info!("chat: id={} name={} msg={msg}", p.id, p.name);
                        outgoing.push((None, format!("CHAT {} {msg}\n", p.name)));
                    }
                }
            }
        }

        for (slot, id, name, color) in new_joins {
            let mut welcome = format!("WELCOME {id} {}\n", port);
            for blk in scene.blocks() {
                let p = blk.pos();
                welcome.push_str(&format!("SET {} {} {} {}\n", p.x, p.y, p.z, blk.idx() + 1));
            }
            for (&oslot, other) in &players {
                if other.active && !other.dead && oslot != slot {
                    welcome.push_str(&format!(
                        "JOIN {} {} {}\n",
                        other.id, other.name, other.color
                    ));
                }
            }
            if let Some(p) = players.get_mut(&slot) {
                p.send(&welcome);
            }
            broadcast(&mut players, &format!("JOIN {id} {name} {color}\n"), None);
        }

        for (skip, msg) in outgoing {
            broadcast(&mut players, &msg, skip);
        }

        let dead_slots: Vec<(usize, Option<(u32, String)>)> = players
            .iter()
            .filter(|(_, p)| p.dead)
            .map(|(&s, p)| {
                (
                    s,
                    if p.active {
                        Some((p.id, p.name.clone()))
                    } else {
                        None
                    },
                )
            })
            .collect();
        for (slot, info_opt) in dead_slots {
            players.remove(&slot);
            if let Some((id, name)) = info_opt {
                info!("player left: id={id} name={name} slot={slot}");
                broadcast(&mut players, &format!("LEAVE {id}\n"), None);
            } else {
                info!("connection closed before join: slot={slot}");
            }
        }

        let now = Instant::now();
        if now >= next_tick {
            let mut pos_msgs = Vec::new();
            for p in players.values_mut() {
                if p.active && !p.dead && now.duration_since(p.last_udp) < INPUT_TIMEOUT {
                    p.step_move(&scene);
                }
                if p.active && !p.dead {
                    pos_msgs.push(format!(
                        "POS {} {:.3} {:.3} {:.3} {:.2} {:.2}\n",
                        p.id, p.pos.x, p.pos.y, p.pos.z, p.yaw, p.pitch
                    ));
                }
            }
            for msg in pos_msgs {
                broadcast(&mut players, &msg, None);
            }
            next_tick = now + Duration::from_millis(TICK_MS);
        }

        thread::sleep(Duration::from_millis(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{TERRAINS, create};
    use std::collections::HashSet;

    #[test]
    fn terrain_copies_load_independently() {
        let dir = std::env::temp_dir().join(format!("voxst-terrain-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut shapes = HashSet::new();
        for &(terrain, _) in TERRAINS {
            let path = create(&dir, terrain, terrain).unwrap();
            let source = format!("world/{terrain}.lua");
            let original = fs::read(&source).unwrap();
            assert_eq!(fs::read(&path).unwrap(), original);
            let mut scene = Scene::new();
            let mut file = load_world(&path, &mut scene).unwrap();
            assert!(!is_blocked(&scene, DVec3::new(0., 3., 5.)), "{terrain}");
            let shape: Vec<_> = scene.blocks().map(|b| (b.pos(), b.idx())).collect();
            assert!(!shape.is_empty() && shapes.insert(shape), "{terrain}");
            assert!(load_world(&path, &mut Scene::new()).is_err());
            append_set(&mut file, 30, 20, 30, 2).unwrap();
            drop(file);
            assert_eq!(
                create(&dir, terrain, terrain).unwrap_err().kind(),
                io::ErrorKind::AlreadyExists
            );
            let mut reloaded = Scene::new();
            load_world(&path, &mut reloaded).unwrap();
            assert!(reloaded.exists(IVec3::new(30, 20, 30)));
            assert_eq!(fs::read(&source).unwrap(), original);
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn reject_invalid_save_names() {
        for name in ["", "..", "../cabin", "a/b", "a.lua", &"a".repeat(33)] {
            assert!(create(Path::new("."), name, "flat").is_err());
        }
    }
}
