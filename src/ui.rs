use crate::{
    net::NetClient,
    profile::{PALETTE, Profile, swatch},
    render::Framebuffer,
    world_menu,
};
use crossterm::{
    event::{self, Event, KeyCode},
    style::Color,
    terminal,
};
use std::{
    io::{self, Write},
    net::SocketAddrV4,
    path::PathBuf,
};
use unicode_width::UnicodeWidthStr;

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb { r, g, b }
}
pub const INK: Color = rgb(15, 25, 43);
pub const PANEL: Color = rgb(32, 51, 72);
pub const ACCENT: Color = rgb(146, 245, 189);
pub const MUTED: Color = rgb(170, 197, 215);
pub const LIGHT: Color = rgb(244, 246, 226);
pub const GOLD: Color = rgb(255, 204, 109);

pub fn size() -> io::Result<(usize, usize)> {
    let (w, h) = terminal::size()?;
    Ok((w.max(1) as usize, h.max(1) as usize))
}

pub fn center(f: &mut Framebuffer, y: usize, s: &str, c: Color) {
    f.text(f.width().saturating_sub(s.width()) / 2, y, s, c);
}

pub fn backdrop() -> io::Result<Framebuffer> {
    let (w, h) = size()?;
    let mut f = Framebuffer::new(w, h);
    for y in 0..h {
        let t = (y * 100 / h) as u8;
        f.stripe(0, y, w, rgb(19 + t, 34 + t, 62 + t));
    }
    for x in 0..w {
        let u = (x / 3) as f64;
        let ridge =
            (h as f64 * (0.60 + 0.13 * (u * 0.38).sin() + 0.05 * (u * 0.87).cos())) as usize;
        let bank = (h as f64 * (0.81 + 0.08 * (u * 0.52).cos())) as usize;
        for y in ridge..h {
            let c = if y == bank {
                rgb(72, 145, 116)
            } else if y > bank {
                rgb(21, 60, 65)
            } else if y == ridge {
                rgb(79, 135, 148)
            } else {
                rgb(42, 81, 107)
            };
            f.write_bg(x, y, c);
        }
        if x % 13 == 4 {
            f.text(x, (x * 47 % 17) * h / 48, "·", MUTED);
        }
    }
    Ok(f)
}

pub fn card(f: &mut Framebuffer, rows: usize, title: &str) -> (usize, usize) {
    let n = f.width().min(56);
    let x = (f.width() - n) / 2;
    let y = f.height().saturating_sub(rows) / 2;
    for i in 0..rows {
        f.stripe(x, y + i, n, INK);
    }
    f.stripe(x, y, n, PANEL);
    center(f, y, title, ACCENT);
    (x + 1, y)
}

pub fn key() -> io::Result<KeyCode> {
    loop {
        match event::read()? {
            Event::Resize(..) => return Ok(KeyCode::Null),
            Event::Key(k) if !k.kind.is_release() => return Ok(k.code),
            _ => {}
        }
    }
}

pub fn help(f: &mut Framebuffer, address: &str, offset: &mut usize) {
    let lines = [
        "W A S D     Move",
        "Space / '   Fly up / down",
        "H J K L     Look left / down / up / right",
        "1-4  - / =  Select a block",
        "C / X       Place / break",
        "T           Chat and history",
        "Up / Down   Scroll chat   Enter send",
        "P           Name and color",
        "? / F1      Toggle help",
        "Esc         Close panel / leave world",
        "Q           Quit",
    ];
    let rows = f.height().clamp(5, lines.len() + 5);
    let (x, y) = card(f, rows, "HELP");
    center(f, y + 1, address, GOLD);
    *offset = (*offset).min(lines.len().saturating_sub(rows - 5));
    for (i, line) in lines.iter().skip(*offset).take(rows - 5).enumerate() {
        f.text(x + 1, y + 3 + i, line, LIGHT);
    }
    center(f, y + rows - 1, "Up / Down   Esc back", MUTED);
}

fn preview(f: &mut Framebuffer, y: usize, name: &str, color: usize) {
    use crate::game::{Camera, Player, Scene};
    let mut scene = Scene::new();
    scene.update_player(1, Player::new(1, glam::IVec3::ZERO, color));
    let width = f.width().min(52);
    let mut image = Framebuffer::new(width, 8);
    let camera = Camera {
        pos: glam::DVec3::new(0., -0.5, 2.1),
        yaw: 0.,
        pitch: 0.,
        width,
        height: 8,
        aspect_ratio: width as f64 / 16.,
    };
    for row in 0..8 {
        image.stripe(0, row, width, INK);
    }
    // Use the same body, glyph, name projection and color as other clients.
    crate::render::render_scene(
        &mut image,
        &scene,
        &[],
        &camera,
        &[(1, name.to_owned())].into(),
    );
    f.blit(&image, (f.width() - width) / 2, y);
}

pub fn edit(
    out: &mut impl Write,
    p: &mut Profile,
    auto: usize,
    assigned: Option<&str>,
) -> io::Result<bool> {
    let mut draft = p.clone();
    let mut replace = true;
    let mut error = String::new();
    loop {
        let mut f = backdrop()?;
        let large = f.height() >= 18;
        let (x, y) = card(&mut f, if large { 18 } else { 11 }, "PLAYER");
        f.text(x + 2, y + 2, "Name", MUTED);
        f.text(
            x + 9,
            y + 2,
            &format!("{}_", draft.name),
            if replace { GOLD } else { LIGHT },
        );
        f.text(x + 2, y + 4, "Color", MUTED);
        f.text(
            x + 9,
            y + 4,
            &format!("<  @@  {}  >", PALETTE[draft.color].0),
            swatch(draft.color),
        );
        let effective = if draft.color == 0 { auto } else { draft.color };
        let label = if draft.name == p.name {
            assigned.unwrap_or(&draft.name)
        } else {
            &draft.name
        };
        let end = if large {
            preview(&mut f, y + 6, label, effective);
            y + 14
        } else {
            center(&mut f, y + 5, &format!("{label}  @@@@"), swatch(effective));
            center(&mut f, y + 6, "@@@@", swatch(effective));
            y + 7
        };
        center(&mut f, end, &error, Color::Red);
        center(&mut f, end + 1, "Type name   Left / Right color", MUTED);
        center(&mut f, end + 2, "Enter save   Esc cancel", ACCENT);
        f.present(out)?;
        match key()? {
            KeyCode::Esc => return Ok(false),
            KeyCode::Left => draft.color = (draft.color + PALETTE.len() - 1) % PALETTE.len(),
            KeyCode::Right => draft.color = (draft.color + 1) % PALETTE.len(),
            KeyCode::Backspace => {
                draft.name.pop();
                replace = false;
            }
            KeyCode::Char(c) if !c.is_whitespace() && !c.is_control() => {
                if replace {
                    draft.name.clear();
                    replace = false;
                }
                if draft.name.chars().count() < 24 {
                    draft.name.push(c);
                }
            }
            KeyCode::Enter if draft.name.is_empty() => error = "Enter a name".into(),
            KeyCode::Enter => match draft.save() {
                Ok(()) => {
                    *p = draft;
                    return Ok(true);
                }
                Err(e) => error = e.to_string(),
            },
            _ => {}
        }
    }
}

pub fn address(s: &str) -> Option<SocketAddrV4> {
    s.parse()
        .ok()
        .or_else(|| Some(SocketAddrV4::new(s.parse().ok()?, 46000)))
        .filter(|a| a.port() != 0)
}

fn address_hint(input: &str) -> String {
    let (ip, port) = input.split_once(':').unwrap_or((input, ""));
    let mut parts = ip.split('.');
    let fields = (0..4)
        .map(|_| {
            let part = parts.next().unwrap_or("");
            format!("{part:_<3}")
        })
        .collect::<Vec<_>>()
        .join(".");
    format!(
        "{fields}:{}",
        if input.contains(':') {
            format!("{port}_")
        } else {
            "46000".into()
        }
    )
}

fn join(out: &mut impl Write, p: &Profile) -> io::Result<Option<NetClient>> {
    let mut input = String::new();
    let mut error = String::new();
    loop {
        let mut f = backdrop()?;
        let (_, y) = card(&mut f, 9, "MULTIPLAYER");
        center(
            &mut f,
            y + 2,
            "IPv4 or IPv4:port   /   default 46000",
            MUTED,
        );
        center(&mut f, y + 4, &address_hint(&input), LIGHT);
        center(&mut f, y + 6, &error, GOLD);
        center(&mut f, y + 7, "Enter connect   Esc back", ACCENT);
        f.present(out)?;
        match key()? {
            KeyCode::Esc => return Ok(None),
            KeyCode::Enter => {
                if let Some(addr) = address(&input) {
                    center(&mut f, y + 5, "Connecting...", ACCENT);
                    f.present(out)?;
                    match NetClient::join(addr, p) {
                        Ok(net) => return Ok(Some(net)),
                        Err(e) => error = e.to_string(),
                    }
                } else {
                    error = "Example: 192.168.1.20:46000".into();
                }
            }
            KeyCode::Backspace => {
                error.clear();
                input.pop();
            }
            KeyCode::Char(c)
                if c.is_ascii_digit()
                    && !input.contains(':')
                    && input.matches('.').count() < 3
                    && input.rsplit('.').next().unwrap().len() == 3 =>
            {
                input.push('.');
                input.push(c);
                error.clear();
            }
            KeyCode::Char(c)
                if input.len() < 21
                    && match c {
                        '.' => {
                            !input.contains(':')
                                && input.matches('.').count() < 3
                                && input.ends_with(|c: char| c.is_ascii_digit())
                        }
                        ':' => {
                            !input.contains(':')
                                && input.matches('.').count() == 3
                                && !input.ends_with('.')
                        }
                        '0'..='9' => {
                            input.rsplit(['.', ':']).next().unwrap().len()
                                < if input.contains(':') { 5 } else { 3 }
                        }
                        _ => false,
                    } =>
            {
                error.clear();
                input.push(c)
            }
            _ => {}
        }
    }
}

pub type Session = (NetClient, Option<PathBuf>);
// Draw the bundled world once per terminal size. The title screen never
// starts a server or evaluates a player save.
fn landscape(w: usize, h: usize, tex: &crate::game::TextureLoader) -> io::Result<Framebuffer> {
    let mut scene = crate::game::Scene::new();
    crate::server::populate(include_str!("../world/sky.lua"), &mut scene)
        .map_err(|e| io::Error::other(e.to_string()))?;
    let mut f = crate::sky(w, h);
    let cam = crate::game::Camera {
        pos: glam::DVec3::new(0., 5., 10.),
        yaw: 3.,
        pitch: -8.,
        width: w,
        height: h,
        aspect_ratio: crate::viewport_aspect(w, h),
    };
    crate::render::render_scene(&mut f, &scene, tex.textures(), &cam, &Default::default());
    Ok(f)
}

pub fn lobby(
    out: &mut impl Write,
    p: &mut Profile,
    listen: &mut bool,
    tex: &crate::game::TextureLoader,
) -> io::Result<Option<Session>> {
    let mut pick = 0;
    let (w, h) = size()?;
    let mut bg = landscape(w, h, tex)?;
    let mut help_offset = None;
    loop {
        let (w, h) = size()?;
        if w != bg.width() || h != bg.height() {
            bg = landscape(w, h, tex)?;
        }
        let mut f = bg.clone();
        let tall = h >= 19 && w >= 38;
        let y = h.saturating_sub(if tall { 19 } else { 10 }) / 2;
        if tall {
            for (i, row) in [
                "@   @  @@@  @   @  @@@@ @@@@@",
                "@   @ @   @  @ @  @       @  ",
                "%   % %   %   %    %%%    %  ",
                " # #  #   #  # #      #   #  ",
                "  *    ***  *   * ****    *  ",
            ]
            .iter()
            .enumerate()
            {
                center(&mut f, y + i, row, if i < 3 { LIGHT } else { ACCENT });
            }
        } else {
            center(&mut f, y, "V O X S T", ACCENT);
        }
        let top = y + if tall { 6 } else { 1 };
        center(
            &mut f,
            top,
            &format!("  {}  /  {}  ", p.name, PALETTE[p.color].0),
            swatch(p.color),
        );
        let labels = [
            "Local worlds",
            if *listen {
                "Listen    [ON]"
            } else {
                "Listen   [OFF]"
            },
            "Multiplayer",
            "Player",
            "Quit",
        ];
        for (i, label) in labels.iter().enumerate() {
            let row = top + 2 + i * if tall { 2 } else { 1 };
            let text = if pick == i {
                format!("  > {label:^16} <  ")
            } else {
                format!("    {label:^16}    ")
            };
            center(&mut f, row, &text, if pick == i { GOLD } else { LIGHT });
        }
        let hint = if pick == 1 {
            if *listen {
                "  LAN open on all interfaces  "
            } else {
                "  Local play only  "
            }
        } else {
            "  Up / Down   Enter select   ? Help  "
        };
        center(&mut f, top + if tall { 12 } else { 7 }, hint, ACCENT);
        if let Some(offset) = &mut help_offset {
            help(&mut f, "Start a world to see its address", offset);
        }
        f.present(out)?;
        let key = key()?;
        if let Some(offset) = &mut help_offset {
            match key {
                KeyCode::Down => *offset += 1,
                KeyCode::Up => *offset = offset.saturating_sub(1),
                KeyCode::Null => {}
                _ => help_offset = None,
            }
            continue;
        }
        match key {
            KeyCode::Up => pick = (pick + labels.len() - 1) % labels.len(),
            KeyCode::Down => pick = (pick + 1) % labels.len(),
            KeyCode::Char('q') => return Ok(None),
            KeyCode::F(1) | KeyCode::Char('?') => help_offset = Some(0),
            KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if pick == 1 => *listen = !*listen,
            KeyCode::Enter => match pick {
                0 => {
                    if let Some((net, path)) = world_menu::open(out, p, *listen)? {
                        return Ok(Some((net, Some(path))));
                    }
                }
                1 => *listen = !*listen,
                2 => {
                    if let Some(net) = join(out, p)? {
                        return Ok(Some((net, None)));
                    }
                }
                3 => {
                    edit(out, p, 1, None)?;
                }
                _ => return Ok(None),
            },
            _ => {}
        }
    }
}

#[test]
fn address_defaults_and_validation() {
    assert_eq!(address_hint(""), "___.___.___.___:46000");
    assert_eq!(address("127.0.0.1").unwrap().port(), 46000);
    assert_eq!(address("192.168.1.4:1234").unwrap().port(), 1234);
    assert!(address("300.0.0.1").is_none());
    assert!(address("10.0.0.1:0").is_none());
}
