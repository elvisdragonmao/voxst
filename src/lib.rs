use crossterm::{
    cursor,
    event::{
        self, Event, KeyCode, KeyEvent, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
        PushKeyboardEnhancementFlags,
    },
    execute,
    style::{Color, SetBackgroundColor, SetForegroundColor},
    terminal,
};
use glam::{DVec3, IVec3};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    io, thread,
    time::{Duration, Instant},
};

mod chat;
pub mod core;
pub mod game;
pub mod net;
pub mod profile;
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
    kb_enhanced: bool,
}

impl TerminalGuard {
    fn enter(stdout: &mut io::Stdout, kb_enhanced: bool) -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        execute!(
            stdout,
            terminal::EnterAlternateScreen,
            terminal::DisableLineWrap,
            cursor::Hide
        )?;
        if kb_enhanced {
            execute!(
                stdout,
                PushKeyboardEnhancementFlags(
                    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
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
            event::DisableBracketedPaste,
            terminal::EnableLineWrap,
            terminal::LeaveAlternateScreen,
        );
        let _ = terminal::disable_raw_mode();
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
    chat: &mut chat::Chat,
) -> bool {
    if chat.open {
        chat.key(*event, net);
        return false;
    }
    if let Some(c) = event.code.as_char().map(|c| c.to_ascii_lowercase()) {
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
    mut profile: profile::Profile,
    mut session: Option<ui::Session>,
) -> Result<(), Box<dyn Error>> {
    let tex_loader = TextureLoader::bundled();
    let kb_enhanced = terminal::supports_keyboard_enhancement().unwrap_or(false);
    let clear_keys = !kb_enhanced;

    let mut stdout = io::stdout();
    let _term_guard = TerminalGuard::enter(&mut stdout, kb_enhanced)?;

    loop {
        let (net, path) = match session.take() {
            Some(s) => s,
            None => match ui::lobby(&mut stdout, &mut profile)? {
                Some(s) => s,
                None => return Ok(()),
            },
        };
        match play(
            &mut profile,
            net,
            path.as_deref(),
            clear_keys,
            &tex_loader,
            &mut stdout,
        )? {
            Exit::Quit => return Ok(()),
            Exit::Title => {}
            Exit::Switch(next) => session = Some(next),
        }
    }
}

enum Exit {
    Quit,
    Title,
    Switch(ui::Session),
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

fn play(
    profile: &mut profile::Profile,
    mut net: NetClient,
    current: Option<&std::path::Path>,
    clear_keys: bool,
    tex_loader: &TextureLoader,
    stdout: &mut io::Stdout,
) -> Result<Exit, Box<dyn Error>> {
    let (mut width, mut height) = ui::size()?;
    let mut background = sky(width, height);
    let mut fb = background.clone();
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
    let mut chat = chat::Chat::default();
    let mut colors = HashMap::new();
    let mut redraw = false;
    let mut last_input = Instant::now();
    let mut last_mask = 0u8;

    'game_loop: loop {
        timer.update();

        if clear_keys && !chat.open {
            keys.clear();
        }
        while event::poll(Duration::ZERO)? {
            match event::read()? {
                Event::Key(event) => {
                    if !chat.open && event.kind.is_press() {
                        match event.code {
                            KeyCode::Esc => return Ok(Exit::Title),
                            KeyCode::Char('m' | 'M' | 'p' | 'P' | '?') | KeyCode::F(1) => {
                                keys.clear();
                                net.send_input(0, cam.yaw, cam.pitch);
                                match event.code {
                                    KeyCode::Char('m' | 'M') => {
                                        if let Some((net, path)) =
                                            world_menu::open(stdout, profile, current)?
                                        {
                                            return Ok(Exit::Switch((net, Some(path))));
                                        }
                                    }
                                    KeyCode::Char('p' | 'P') => {
                                        if ui::edit(stdout, profile)? {
                                            net.profile(profile)?;
                                        }
                                    }
                                    _ => ui::help(stdout)?,
                                }
                                timer.update();
                                redraw = true;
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
                        execute!(stdout, event::EnableBracketedPaste)?;
                    } else if was_open && !chat.open {
                        execute!(stdout, event::DisableBracketedPaste)?;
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
            background = sky(width, height);
            redraw = false;
        }
        if !chat.open {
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
            cam.pos = cam.pos.lerp(target_pos, (timer.delta() * 20.0).min(1.0));
        }

        fb.clone_from(&background);
        render::render_scene(&mut fb, &scene, tex_loader.textures(), &cam, &player_names);
        fb.write(width / 2, height / 2, '+', ui::LIGHT);
        let label = current
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("Online");
        fb.stripe(0, 0, width, ui::INK);
        let own = net
            .my_id()
            .and_then(|id| colors.get(&id))
            .copied()
            .unwrap_or(profile.color);
        fb.text(
            1,
            0,
            &format!(
                "{}  /  {label}    {:.0}  {:.0}  {:.0}",
                profile.name, cam.pos.x, cam.pos.y, cam.pos.z
            ),
            profile::swatch(own),
        );
        if width >= 65
            && width
                > 48 + unicode_width::UnicodeWidthStr::width(label)
                    + unicode_width::UnicodeWidthStr::width(profile.name.as_str())
        {
            fb.text(width - 27, 0, "T Chat   M Worlds   ? Help", ui::MUTED);
        }
        fb.stripe(0, height - 1, width, ui::INK);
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
        fb.present(stdout)?;
        thread::sleep(Duration::from_millis(10));
    }
    Ok(Exit::Quit)
}
