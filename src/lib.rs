use crossterm::{
    cursor,
    event::{
        self, Event, KeyCode, KeyEvent, KeyModifiers, KeyboardEnhancementFlags, ModifierKeyCode,
        PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute,
    style::{Color, SetBackgroundColor, SetForegroundColor},
    terminal,
};
use glam::{DVec3, IVec3};
use std::{
    collections::HashMap,
    error::Error,
    io, thread,
    time::{Duration, Instant},
};

mod chat;
pub mod core;
pub mod game;
pub mod net;
pub mod profile;
mod recent;
pub mod render;
pub mod server;
mod ui;
pub mod world;
mod world_menu;

use core::{Ray, Timer};
use game::{Camera, Player, Scene, TextureLoader, block::NUM_BLOCKS};
use net::{NetClient, NetMsg};
use render::Framebuffer;

struct TerminalGuard {
    enhanced: bool,
    game_keys: bool,
}

impl TerminalGuard {
    fn enter(stdout: &mut io::Stdout, enhanced: bool) -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let guard = Self {
            enhanced,
            game_keys: false,
        };
        execute!(
            stdout,
            terminal::EnterAlternateScreen,
            terminal::DisableLineWrap,
            event::EnableFocusChange,
            cursor::Hide
        )?;
        Ok(guard)
    }

    fn set_game_keys(&mut self, stdout: &mut io::Stdout, enable: bool) -> io::Result<()> {
        if !self.enhanced || enable == self.game_keys {
            return Ok(());
        }
        if enable {
            execute!(
                stdout,
                PushKeyboardEnhancementFlags(
                    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                        | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
                )
            )?;
        } else {
            execute!(stdout, PopKeyboardEnhancementFlags)?;
        }
        self.game_keys = enable;
        Ok(())
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let mut stdout = io::stdout();
        if self.game_keys {
            let _ = execute!(stdout, PopKeyboardEnhancementFlags);
        }
        let _ = execute!(
            stdout,
            SetBackgroundColor(Color::Reset),
            SetForegroundColor(Color::Reset),
            cursor::Show,
            event::DisableFocusChange,
            event::DisableBracketedPaste,
            terminal::EnableLineWrap,
            terminal::LeaveAlternateScreen,
        );
        let _ = terminal::disable_raw_mode();
    }
}

type HeldKeys = HashMap<char, Instant>;
const MOTION_KEYS: &str = "wasd hjkl'";
const SHIFT: char = '\u{1}';

fn expire_legacy_keys(keys: &mut HeldKeys, now: Instant) {
    keys.retain(|_, last| now.duration_since(*last) < Duration::from_millis(90));
}

fn calc_move_mask(keys: &HeldKeys, chat_open: bool) -> u8 {
    let mut move_mask = 0u8;
    if !chat_open {
        if keys.contains_key(&'w') {
            move_mask |= 0x01;
        }
        if keys.contains_key(&'s') {
            move_mask |= 0x02;
        }
        if keys.contains_key(&'a') {
            move_mask |= 0x04;
        }
        if keys.contains_key(&'d') {
            move_mask |= 0x08;
        }
        if keys.contains_key(&' ') {
            move_mask |= 0x10;
        }
        if keys.contains_key(&'\'') || keys.contains_key(&SHIFT) {
            move_mask |= 0x20;
        }
    }
    move_mask
}

fn base_key(c: char) -> char {
    if c == '"' {
        '\''
    } else {
        c.to_ascii_lowercase()
    }
}

fn track_shift(event: &KeyEvent, keys: &mut HeldKeys) {
    let held = match event.code {
        KeyCode::Modifier(ModifierKeyCode::LeftShift | ModifierKeyCode::RightShift) => {
            !event.kind.is_release()
        }
        KeyCode::Char(c) if MOTION_KEYS.contains(base_key(c)) => {
            let shift = event.modifiers.contains(KeyModifiers::SHIFT);
            if shift && event.kind.is_release() {
                return;
            }
            shift
        }
        _ => return,
    };
    if held {
        keys.insert(SHIFT, Instant::now());
    } else {
        keys.remove(&SHIFT);
    }
}

fn handle_key_event(
    event: &KeyEvent,
    keys: &mut HeldKeys,
    scene: &Scene,
    cam: &Camera,
    blk_idx: &mut usize,
    net: &mut NetClient,
    chat: &mut chat::Chat,
) -> bool {
    if chat.open {
        chat.key(*event, net);
        return false;
    }
    track_shift(event, keys);
    if let Some(c) = event.code.as_char().map(base_key) {
        if event.kind.is_press() {
            match c {
                'q' => return true,
                't' => {
                    chat.start();
                    keys.clear();
                }
                '1'..='4' => *blk_idx = (c as u8 - b'1') as usize,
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
                _ => {}
            }
        }
        if event.kind.is_release() {
            keys.remove(&c);
        } else if MOTION_KEYS.contains(c) {
            keys.insert(c, Instant::now());
        }
    }
    false
}

pub fn run(
    mut profile: profile::Profile,
    mut session: Option<ui::Session>,
) -> Result<(), Box<dyn Error>> {
    let tex_loader = TextureLoader::bundled();
    let kb_enhanced = std::env::var("VOXST_KEYBOARD").as_deref() != Ok("legacy")
        && terminal::supports_keyboard_enhancement().unwrap_or(false);

    let mut stdout = io::stdout();
    let mut listen = false;
    let mut term_guard = TerminalGuard::enter(&mut stdout, kb_enhanced)?;

    loop {
        term_guard.set_game_keys(&mut stdout, false)?;
        let (net, path) = match session.take() {
            Some(s) => s,
            None => match ui::lobby(
                &mut stdout,
                &mut profile,
                &mut listen,
                &tex_loader,
                kb_enhanced,
            )? {
                Some(s) => s,
                None => return Ok(()),
            },
        };
        match play(
            &mut profile,
            net,
            path.as_deref(),
            &mut term_guard,
            &tex_loader,
            &mut stdout,
        )? {
            Exit::Quit => return Ok(()),
            Exit::Title => {}
        }
    }
}

enum Exit {
    Quit,
    Title,
}

fn sky(width: usize, height: usize) -> Framebuffer {
    let mut fb = Framebuffer::new(width, height);
    for y in 0..fb.height() {
        for x in 0..fb.width() {
            let alpha = y as f64 / (fb.height() - 1).max(1) as f64;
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

    fb
}

fn viewport_aspect(width: usize, height: usize) -> f64 {
    let pixels = terminal::window_size()
        .ok()
        .filter(|s| s.columns as usize == width && s.rows as usize == height)
        .map(|s| (s.width, s.height));
    game::camera::aspect_ratio(width, height, pixels)
}

fn play(
    profile: &mut profile::Profile,
    mut net: NetClient,
    current: Option<&std::path::Path>,
    term_guard: &mut TerminalGuard,
    tex_loader: &TextureLoader,
    stdout: &mut io::Stdout,
) -> Result<Exit, Box<dyn Error>> {
    let (mut width, mut height) = ui::size()?;
    let mut background = sky(width, height);
    let mut fb = background.clone();
    term_guard.set_game_keys(stdout, true)?;
    let mut cam = Camera {
        pos: DVec3::new(0.5, 2.0, 5.5),
        yaw: 0.0f64,
        pitch: 0.0f64,
        width,
        height,
        aspect_ratio: viewport_aspect(width, height),
    };
    let mut target_pos = cam.pos;
    let mut has_initial_pos = false;

    let mut timer = Timer::new();
    let mut keys = HeldKeys::new();
    let mut scene = Scene::new();
    let mut player_names: HashMap<usize, String> = HashMap::new();
    let mut blk_idx = 0;
    let mut chat = chat::Chat::default();
    let mut colors = HashMap::new();
    let mut redraw = false;
    let mut last_input = Instant::now();
    let mut last_mask = 0u8;
    let mut help_offset: Option<usize> = None;
    let mut address = String::new();
    let mut frames = 0;
    let mut fps = 0;
    let mut sample = Instant::now();

    'game_loop: loop {
        timer.update();

        if !term_guard.enhanced {
            expire_legacy_keys(&mut keys, Instant::now());
        }
        while event::poll(Duration::ZERO)? {
            match event::read()? {
                Event::Key(event) => {
                    let mut event = event;
                    if event.code == KeyCode::Char('/')
                        && event.modifiers.contains(KeyModifiers::SHIFT)
                        && !chat.open
                    {
                        event.code = KeyCode::Char('?');
                    }
                    if let Some(offset) = &mut help_offset {
                        if !event.kind.is_release() {
                            match ui::nav(event.code) {
                                KeyCode::Down => *offset += 1,
                                KeyCode::Up => *offset = offset.saturating_sub(1),
                                KeyCode::Esc | KeyCode::Char('?') | KeyCode::F(1) => {
                                    help_offset = None;
                                    term_guard.set_game_keys(stdout, true)?;
                                }
                                _ => {}
                            }
                        }
                        continue;
                    }
                    if !chat.open && event.kind.is_press() {
                        match event.code {
                            KeyCode::Esc => return Ok(Exit::Title),
                            KeyCode::Char('p' | 'P' | '?') | KeyCode::F(1) => {
                                keys.clear();
                                net.send_input(0, cam.yaw, cam.pitch);
                                term_guard.set_game_keys(stdout, false)?;
                                if matches!(event.code, KeyCode::Char('p' | 'P')) {
                                    let mine = net.my_id();
                                    let auto = profile::allocate(
                                        0,
                                        colors
                                            .iter()
                                            .filter(|(id, _)| Some(**id) != mine)
                                            .map(|(_, c)| *c),
                                    );
                                    let assigned = mine
                                        .and_then(|id| player_names.get(&(id as usize)))
                                        .map(String::as_str);
                                    let mut bg = ui::Backdrop::new(
                                        &scene,
                                        &player_names,
                                        tex_loader,
                                        (cam.pos, cam.yaw, cam.pitch),
                                    );
                                    if ui::edit(stdout, &mut bg, profile, auto, assigned)? {
                                        net.profile(profile)?;
                                    }
                                    term_guard.set_game_keys(stdout, true)?;
                                    timer.update();
                                    sample = Instant::now();
                                    frames = 0;
                                    redraw = true;
                                } else {
                                    help_offset = Some(0);
                                    address = net.address_label();
                                }
                                continue;
                            }
                            _ => {}
                        }
                    }
                    let was_open = chat.open;
                    let quit = handle_key_event(
                        &event,
                        &mut keys,
                        &scene,
                        &cam,
                        &mut blk_idx,
                        &mut net,
                        &mut chat,
                    );
                    if !was_open && chat.open {
                        term_guard.set_game_keys(stdout, false)?;
                        execute!(stdout, event::EnableBracketedPaste)?;
                    } else if was_open && !chat.open {
                        execute!(stdout, event::DisableBracketedPaste)?;
                        term_guard.set_game_keys(stdout, true)?;
                    }
                    if quit {
                        break 'game_loop;
                    }
                }
                Event::Resize(..) => redraw = true,
                Event::Paste(text) if chat.open => chat.insert(&text),
                Event::FocusLost => keys.clear(),
                _ => {}
            }
        }

        if redraw {
            (width, height) = ui::size()?;
            cam.width = width;
            cam.height = height;
            cam.aspect_ratio = viewport_aspect(width, height);
            background = sky(width, height);
            redraw = false;
        }
        if !chat.open {
            let rotate_speed = 90.0;
            if keys.contains_key(&'h') {
                cam.yaw += timer.delta() * rotate_speed;
            }
            if keys.contains_key(&'l') {
                cam.yaw -= timer.delta() * rotate_speed;
            }
            if keys.contains_key(&'j') {
                cam.pitch -= timer.delta() * rotate_speed;
            }
            if keys.contains_key(&'k') {
                cam.pitch += timer.delta() * rotate_speed;
            }
            cam.pitch = cam.pitch.clamp(-89.0, 89.0);
        }

        let move_mask = calc_move_mask(&keys, chat.open);
        if move_mask != last_mask || last_input.elapsed() >= Duration::from_millis(20) {
            net.send_input(move_mask, cam.yaw, cam.pitch);
            last_mask = move_mask;
            last_input = Instant::now();
        }

        while let Ok(msg) = net.try_recv() {
            match msg {
                NetMsg::Welcome(_, _) => {}
                NetMsg::Join(id, player_name, color) => {
                    colors.insert(id, color);
                    if Some(id) != net.my_id() && !player_names.contains_key(&(id as usize)) {
                        chat.push(format!("* {} joined", player_name));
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
                        scene.update_player(
                            id as usize,
                            Player::new(id as usize, ipos, *colors.get(&id).unwrap_or(&0)),
                        );
                    }
                }
                NetMsg::Leave(id) => {
                    scene.remove_player(id as usize);
                    colors.remove(&id);
                    if let Some(player_name) = player_names.remove(&(id as usize)) {
                        chat.push(format!("* {} left", player_name));
                    }
                }
                NetMsg::Chat(name, text) => {
                    chat.push(format!("[{}] {}", name, text));
                }
                NetMsg::Disconnected => {
                    return Err("Lost connection to the game server".into());
                }
            }
        }

        if has_initial_pos {
            let next = cam.pos.lerp(target_pos, (timer.delta() * 20.0).min(1.0));
            cam.pos = if server::is_blocked(&scene, next) {
                target_pos
            } else {
                next
            };
        }

        fb.clone_from(&background);
        render::render_scene(&mut fb, &scene, tex_loader.textures(), &cam, &player_names);
        fb.write(width / 2, height / 2, '+', ui::LIGHT);
        let label = current
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("Online");
        fb.shade(0, 0, width, 1, ui::INK, ui::OPACITY);
        let own = net
            .my_id()
            .and_then(|id| colors.get(&id))
            .copied()
            .unwrap_or(profile.color);
        if sample.elapsed() >= Duration::from_millis(500) {
            fps = (frames as f64 / sample.elapsed().as_secs_f64()).round() as u32;
            frames = 0;
            sample = Instant::now();
        }
        let display = net
            .my_id()
            .and_then(|id| player_names.get(&(id as usize)))
            .unwrap_or(&profile.name);
        let info = format!(
            "({:.1},{:.1},{:.1})  Yaw {:.0}° Pitch {:.0}°  {} FPS",
            cam.pos.x,
            cam.pos.y,
            cam.pos.z,
            cam.yaw.rem_euclid(360.),
            cam.pitch,
            fps
        );
        let hint = "? Help  Esc Leave";
        let prefix = format!("{display} / {label}  ");
        let prefix = if unicode_width::UnicodeWidthStr::width(prefix.as_str())
            + info.chars().count()
            + hint.len()
            + 4
            <= width
        {
            prefix
        } else {
            String::new()
        };
        if info.chars().count() + hint.len() + 4 <= width {
            fb.text(1, 0, &format!("{prefix}{info}"), profile::swatch(own));
            fb.text(width - hint.len() - 1, 0, hint, ui::LIGHT);
        } else {
            fb.text(
                0,
                0,
                &format!(
                    "({:.0},{:.0},{:.0}) {:.0}°/{:.0}° {fps} FPS",
                    cam.pos.x,
                    cam.pos.y,
                    cam.pos.z,
                    cam.yaw.rem_euclid(360.),
                    cam.pitch
                ),
                ui::LIGHT,
            );
            if width >= 40 {
                fb.text(width - 9, 0, "Esc Leave", ui::MUTED);
            }
        }
        fb.shade(0, height - 1, width, 1, ui::INK, ui::OPACITY);
        if !chat.open {
            let items = ["Dirt", "Grass", "Log", "Planks"];
            let mut x = width.saturating_sub(40) / 2;
            for (i, label) in items.iter().enumerate() {
                let item = if width < 39 {
                    format!(" {} ", i + 1)
                } else {
                    format!(" {} {label} ", i + 1)
                };
                if i == blk_idx {
                    fb.stripe(x, height - 1, item.len(), ui::ACCENT);
                }
                fb.text(
                    x,
                    height - 1,
                    &item,
                    if i == blk_idx { ui::INK } else { ui::LIGHT },
                );
                x += item.len() + 1;
            }
        }
        chat.draw(&mut fb);
        if let Some(offset) = &mut help_offset {
            ui::help(&mut fb, &address, term_guard.enhanced, offset);
        }
        fb.present(stdout)?;
        frames += 1;
        thread::sleep(Duration::from_millis(10));
    }
    Ok(Exit::Quit)
}

#[test]
fn legacy_motion_expires_independently_of_frame_rate() {
    let t = Instant::now();
    let mut keys = HeldKeys::from([('w', t), ('d', t + Duration::from_millis(55))]);
    expire_legacy_keys(&mut keys, t + Duration::from_millis(95));
    assert_eq!(calc_move_mask(&keys, false), 8);
    expire_legacy_keys(&mut keys, t + Duration::from_millis(150));
    assert_eq!(calc_move_mask(&keys, false), 0);
}

#[test]
fn shift_descends_alone_or_with_a_letter() {
    use crossterm::event::KeyEventKind::{Press, Release};
    let mut keys = HeldKeys::new();
    let mut send = |code, modifiers, kind| {
        track_shift(&KeyEvent::new_with_kind(code, modifiers, kind), &mut keys);
        calc_move_mask(&keys, false)
    };
    let shift = KeyCode::Modifier(ModifierKeyCode::LeftShift);
    assert_eq!(send(shift, KeyModifiers::SHIFT, Press), 0x20);
    assert_eq!(send(KeyCode::Char('W'), KeyModifiers::SHIFT, Release), 0x20);
    assert_eq!(send(shift, KeyModifiers::SHIFT, Release), 0);
    assert_eq!(send(KeyCode::Char('W'), KeyModifiers::SHIFT, Press), 0x20);
    assert_eq!(send(KeyCode::Char('w'), KeyModifiers::NONE, Press), 0);
}
