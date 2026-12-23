use crossterm::{
    cursor,
    event::{
        self, Event, KeyCode, KeyEvent, KeyModifiers, KeyboardEnhancementFlags,
        PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute,
    style::{Color, SetBackgroundColor, SetForegroundColor},
    terminal,
};
use glam::{DVec3, IVec3};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    error::Error,
    io, thread,
    time::{Duration, Instant},
};

pub mod core;
pub mod game;
pub mod net;
pub mod render;
pub mod server;
pub mod world;
mod world_menu;

use core::{Ray, Timer};
use game::{Camera, Player, Scene, TextureLoader, block::NUM_BLOCKS};
use net::{NetClient, NetMsg};
use render::Framebuffer;

const CHAT_TTL: Duration = Duration::from_secs(8);
const CHAT_FADE: Duration = Duration::from_secs(2);
const CHAT_MAX_LINES: usize = 8;

struct TerminalGuard {
    kb_enhanced: bool,
}

impl TerminalGuard {
    fn enter(stdout: &mut io::Stdout, kb_enhanced: bool) -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        execute!(stdout, cursor::Hide)?;
        if kb_enhanced {
            execute!(
                stdout,
                PushKeyboardEnhancementFlags(
                    KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
                        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                )
            )?;
        }
        Ok(Self { kb_enhanced })
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let mut stdout = io::stdout();
        if self.kb_enhanced {
            let _ = execute!(stdout, PopKeyboardEnhancementFlags);
        }
        let _ = execute!(
            stdout,
            SetBackgroundColor(Color::Reset),
            SetForegroundColor(Color::Reset),
            cursor::Show,
        );
        let _ = terminal::disable_raw_mode();
    }
}

fn push_chat(chat_log: &mut VecDeque<(String, Instant)>, msg: String) {
    chat_log.push_back((msg, Instant::now()));
    while chat_log.len() > CHAT_MAX_LINES {
        chat_log.pop_front();
    }
}

fn calc_move_mask(keys: &HashSet<char>, chat_open: bool) -> u8 {
    let mut move_mask = 0u8;
    if !chat_open {
        if keys.contains(&'w') {
            move_mask |= 0x01;
        }
        if keys.contains(&'s') {
            move_mask |= 0x02;
        }
        if keys.contains(&'a') {
            move_mask |= 0x04;
        }
        if keys.contains(&'d') {
            move_mask |= 0x08;
        }
        if keys.contains(&' ') {
            move_mask |= 0x10;
        }
        if keys.contains(&'\'') {
            move_mask |= 0x20;
        }
    }
    move_mask
}

fn handle_key_event(
    event: &KeyEvent,
    keys: &mut HashSet<char>,
    scene: &Scene,
    cam: &Camera,
    blk_idx: &mut usize,
    net: &mut NetClient,
    chat_open: &mut bool,
    chat_input: &mut String,
) -> bool {
    if *chat_open {
        if event.kind.is_press() {
            match event.code {
                KeyCode::Esc => {
                    *chat_open = false;
                    chat_input.clear();
                }
                KeyCode::Enter => {
                    let msg = chat_input.trim();
                    if !msg.is_empty() && !net.send_chat(msg) {
                        return true;
                    }
                    *chat_open = false;
                    chat_input.clear();
                }
                KeyCode::Backspace => {
                    chat_input.pop();
                }
                KeyCode::Char(c) if chat_input.len() < 120 => {
                    let ch = if event.modifiers.contains(KeyModifiers::SHIFT) {
                        c.to_ascii_uppercase()
                    } else {
                        c
                    };
                    chat_input.push(ch);
                }
                _ => {}
            }
        }
        return false;
    }

    if let Some(c) = event.code.as_char().map(|c| c.to_ascii_lowercase()) {
        if event.kind.is_press() {
            match c {
                'q' => return true,
                't' => {
                    *chat_open = true;
                    chat_input.clear();
                    keys.clear();
                }
                '=' => *blk_idx = (*blk_idx + 1) % NUM_BLOCKS,
                '-' => {
                    *blk_idx = if *blk_idx == 0 {
                        NUM_BLOCKS - 1
                    } else {
                        *blk_idx - 1
                    }
                }
                'c' => {
                    if let Some((blk, attrib)) = game::raycast(
                        Ray::new(cam.orig(), cam.dir()),
                        scene,
                        (0.01, game::INTERACTION_DIST),
                    ) {
                        let n = IVec3::new(attrib.n.x as i32, attrib.n.y as i32, attrib.n.z as i32);
                        if !net.send_set(blk.pos() + n, *blk_idx + 1) {
                            return true;
                        }
                    }
                }
                'x' => {
                    if let Some((blk, _)) = game::raycast(
                        Ray::new(cam.orig(), cam.dir()),
                        scene,
                        (0.01, game::INTERACTION_DIST),
                    ) && !net.send_set(blk.pos(), 0)
                    {
                        return true;
                    }
                }
                _ => {
                    keys.insert(c);
                }
            }
        }
        if event.kind.is_release() {
            keys.remove(&c);
        }
    }
    false
}

pub fn run(
    width: usize,
    height: usize,
    server_ip: &str,
    port: u16,
    name: &str,
    listen_ip: Option<&str>,
    world: &str,
) -> Result<(), Box<dyn Error>> {
    let mut tex_loader = TextureLoader::new();
    tex_loader.load("assets/textures")?;

    let net = NetClient::connect(server_ip, port, name, listen_ip, world)?;
    let kb_enhanced = terminal::supports_keyboard_enhancement().unwrap_or(false);
    let clear_keys = !kb_enhanced;

    let mut stdout = io::stdout();
    let _term_guard = TerminalGuard::enter(&mut stdout, kb_enhanced)?;

    let mut current = net
        .owns_server()
        .then(|| world::prepare(world.as_ref()))
        .transpose()?;
    let mut session = net;
    loop {
        let Some((next, path)) = play(
            width,
            height,
            name,
            session,
            current.as_deref(),
            clear_keys,
            &tex_loader,
            &mut stdout,
        )?
        else {
            return Ok(());
        };
        session = next;
        current = Some(path);
    }
}

fn play(
    width: usize,
    height: usize,
    name: &str,
    mut net: NetClient,
    current: Option<&std::path::Path>,
    clear_keys: bool,
    tex_loader: &TextureLoader,
    stdout: &mut io::Stdout,
) -> Result<Option<(NetClient, std::path::PathBuf)>, Box<dyn Error>> {
    let mut fb = Framebuffer::new(width, height);
    for y in 0..fb.height() {
        for x in 0..fb.width() {
            let alpha = y as f64 / (fb.height() - 1) as f64;
            fb.write_bg(
                x,
                y,
                Color::Rgb {
                    r: ((1.0 - alpha) * 102.0 + alpha * 41.0).round() as u8,
                    g: ((1.0 - alpha) * 102.0 + alpha * 0.0).round() as u8,
                    b: ((1.0 - alpha) * 153.0 + alpha * 94.0).round() as u8,
                },
            );
        }
    }

    let mut cam = Camera {
        pos: DVec3::new(0.5, 2.0, 5.5),
        yaw: 0.0f64,
        pitch: 0.0f64,
        width,
        height,
    };
    let mut target_pos = cam.pos;
    let mut has_initial_pos = false;

    let mut timer = Timer::new();
    let mut keys = HashSet::new();
    let mut scene = Scene::new();
    let mut player_names: HashMap<usize, String> = HashMap::new();
    let mut blk_idx = 0;
    let mut chat_open = false;
    let mut chat_input = String::new();
    let mut chat_log: VecDeque<(String, Instant)> = VecDeque::new();
    let mut last_input = Instant::now();
    let mut last_mask = 0u8;

    'game_loop: loop {
        timer.update();

        if clear_keys && !chat_open {
            keys.clear();
        }
        while event::poll(Duration::ZERO)? {
            match event::read()? {
                Event::Key(event) => {
                    if !chat_open
                        && event.kind.is_press()
                        && matches!(event.code, KeyCode::Char('m' | 'M'))
                    {
                        keys.clear();
                        net.send_input(0, cam.yaw, cam.pitch);
                        if let Some(next) = world_menu::open(stdout, width, height, name, current)?
                        {
                            return Ok(Some(next));
                        }
                        timer.update();
                        continue;
                    }
                    let quit = handle_key_event(
                        &event,
                        &mut keys,
                        &scene,
                        &cam,
                        &mut blk_idx,
                        &mut net,
                        &mut chat_open,
                        &mut chat_input,
                    );
                    if quit {
                        break 'game_loop;
                    }
                }
                Event::FocusLost => keys.clear(),
                _ => {}
            }
        }

        if !chat_open {
            let rotate_speed = 90.0;
            if keys.contains(&'h') {
                cam.yaw += timer.delta() * rotate_speed;
            }
            if keys.contains(&'l') {
                cam.yaw -= timer.delta() * rotate_speed;
            }
            if keys.contains(&'j') {
                cam.pitch -= timer.delta() * rotate_speed;
            }
            if keys.contains(&'k') {
                cam.pitch += timer.delta() * rotate_speed;
            }
            cam.pitch = cam.pitch.clamp(-89.0, 89.0);
        }

        let move_mask = calc_move_mask(&keys, chat_open);
        if move_mask != last_mask || last_input.elapsed() >= Duration::from_millis(20) {
            net.send_input(move_mask, cam.yaw, cam.pitch);
            last_mask = move_mask;
            last_input = Instant::now();
        }

        while let Ok(msg) = net.try_recv() {
            match msg {
                NetMsg::Welcome(_, _) => {}
                NetMsg::Join(id, player_name) => {
                    if Some(id) != net.my_id() {
                        push_chat(&mut chat_log, format!("* {} joined", player_name));
                    }
                    player_names.insert(id as usize, player_name);
                }
                NetMsg::Set(pos, blk) => {
                    if blk == 0 {
                        scene.remove(pos);
                    } else {
                        scene.try_insert(game::Block::new(blk - 1, pos));
                    }
                }
                NetMsg::Pos(id, pos, _yaw, _pitch) => {
                    if Some(id) == net.my_id() {
                        if !has_initial_pos {
                            cam.pos = pos;
                            target_pos = pos;
                            has_initial_pos = true;
                        } else {
                            target_pos = pos;
                        }
                    } else {
                        let ipos = (pos * 1000.0).round().as_ivec3();
                        scene.update_player(id as usize, Player::new(id as usize, ipos));
                    }
                }
                NetMsg::Leave(id) => {
                    scene.remove_player(id as usize);
                    if let Some(player_name) = player_names.remove(&(id as usize)) {
                        push_chat(&mut chat_log, format!("* {} left", player_name));
                    }
                }
                NetMsg::Chat(name, text) => {
                    push_chat(&mut chat_log, format!("[{}] {}", name, text));
                }
                NetMsg::Disconnected => {
                    return Err("Lost connection to the game server".into());
                }
            }
        }

        if has_initial_pos {
            cam.pos = cam.pos.lerp(target_pos, (timer.delta() * 20.0).min(1.0));
        }

        while let Some((_, ts)) = chat_log.front() {
            if ts.elapsed() >= CHAT_TTL {
                chat_log.pop_front();
            } else {
                break;
            }
        }

        let dbg_msg = format!(
            "x = {:.2}, y = {:.2}, z = {:.2}, yaw = {:.2}, pitch = {:.2}, blk_idx = {blk_idx}",
            cam.pos.x, cam.pos.y, cam.pos.z, cam.yaw, cam.pitch
        );

        fb.clear();
        render::render_scene(&mut fb, &scene, tex_loader.textures(), &cam, &player_names);
        for (i, c) in dbg_msg.chars().enumerate() {
            if i < width {
                fb.write(i, 0, c, Color::White);
            }
        }

        let base_row = height.saturating_sub(2);
        for (idx, (line, ts)) in chat_log.iter().rev().enumerate() {
            if base_row <= idx {
                break;
            }
            let row = base_row - idx;
            let color = if chat_open {
                Color::White
            } else {
                let age = ts.elapsed();
                let fade_start = CHAT_TTL.saturating_sub(CHAT_FADE);
                let alpha = if age <= fade_start {
                    1.0
                } else {
                    (CHAT_TTL.saturating_sub(age).as_secs_f64() / CHAT_FADE.as_secs_f64())
                        .clamp(0.0, 1.0)
                };
                let v = (255.0 * alpha).round() as u8;
                Color::Rgb { r: v, g: v, b: v }
            };
            for (i, c) in line.chars().enumerate() {
                if i < width {
                    fb.write(i, row, c, color);
                }
            }
        }

        if chat_open && height > 0 {
            let prompt = format!("> {}", chat_input);
            for (i, c) in prompt.chars().enumerate() {
                if i < width {
                    fb.write(i, height - 1, c, Color::Yellow);
                }
            }
        }

        fb.write(width / 2, height / 2, '+', Color::White);
        if !chat_open && height > 1 {
            let label = current
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str())
                .unwrap_or("Online");
            for (x, c) in format!("[M] Worlds  /  {label}")
                .chars()
                .take(width)
                .enumerate()
            {
                fb.write(x, height - 1, c, Color::Cyan);
            }
        }
        fb.present(stdout)?;

        thread::sleep(Duration::from_millis(10));
    }

    Ok(None)
}
