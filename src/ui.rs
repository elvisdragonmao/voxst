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

pub fn help(out: &mut impl Write) -> io::Result<()> {
    let lines = [
        "W A S D     Move",
        "Space / '   Fly up / down",
        "H J K L     Look left / down / up / right",
        "1-4  - / =  Select a block",
        "C / X       Place / break",
        "T           Chat and history",
        "Up / Down   Scroll chat   Enter send",
        "Esc         Cancel chat / title screen",
        "M           Local worlds",
        "P           Name and color",
        "? / F1      Controls",
        "Q           Quit",
    ];
    let mut offset = 0usize;
    loop {
        let mut f = backdrop()?;
        let rows = f.height().clamp(4, lines.len() + 4);
        let (x, y) = card(&mut f, rows, "CONTROLS");
        let max = lines.len().saturating_sub(rows - 4);
        offset = offset.min(max);
        for (i, line) in lines.iter().skip(offset).take(rows - 4).enumerate() {
            f.text(x + 1, y + 2 + i, line, LIGHT);
        }
        center(&mut f, y + rows - 1, "Up / Down   Esc back", MUTED);
        f.present(out)?;
        match key()? {
            KeyCode::Down => offset = (offset + 1).min(max),
            KeyCode::Up => offset = offset.saturating_sub(1),
            KeyCode::Null => {}
            _ => return Ok(()),
        }
    }
}

pub fn edit(out: &mut impl Write, p: &mut Profile) -> io::Result<bool> {
    let mut draft = p.clone();
    let mut replace = true;
    let mut error = String::new();
    loop {
        let mut f = backdrop()?;
        let (x, y) = card(&mut f, 11, "PLAYER");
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
            &format!("<  ██  {}  >", PALETTE[draft.color].0),
            swatch(draft.color),
        );
        for i in 1..PALETTE.len() {
            f.text(x + 3 * i, y + 6, "██", swatch(i));
        }
        center(&mut f, y + 7, &error, Color::Red);
        center(&mut f, y + 8, "Type name   Left / Right color", MUTED);
        center(&mut f, y + 9, "Enter save   Esc cancel", ACCENT);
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
        center(&mut f, y + 4, &format!("{input}_"), LIGHT);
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
                input.pop();
            }
            KeyCode::Char(c)
                if input.len() < 21 && (c.is_ascii_digit() || c == '.' || c == ':') =>
            {
                input.push(c)
            }
            _ => {}
        }
    }
}

pub type Session = (NetClient, Option<PathBuf>);
pub fn lobby(out: &mut impl Write, p: &mut Profile) -> io::Result<Option<Session>> {
    let mut pick = 0;
    loop {
        let mut f = backdrop()?;
        let tall = f.height() >= 19;
        let y = f.height().saturating_sub(if tall { 18 } else { 10 }) / 2;
        if tall && f.width() >= 38 {
            for (i, row) in [
                "█   █  ███  █   █  ████ █████",
                "█   █ █   █  █ █  █       █  ",
                "█   █ █   █   █    ███    █  ",
                " █ █  █   █  █ █      █   █  ",
                "  █    ███  █   █ ████    █  ",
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
        if tall && f.height() >= 21 {
            center(&mut f, top + 12, "Up / Down   Enter select   ? Help", LIGHT);
        }
        center(
            &mut f,
            top,
            &format!("{}  /  {}", p.name, PALETTE[p.color].0),
            swatch(p.color),
        );
        let w = f.width().min(34);
        let x = (f.width() - w) / 2;
        for (i, label) in ["Local worlds", "Multiplayer", "Player", "Controls", "Quit"]
            .iter()
            .enumerate()
        {
            let row = top + 2 + i * if tall { 2 } else { 1 };
            f.stripe(x, row, w, if pick == i { ACCENT } else { INK });
            if pick == i {
                f.text(x + 1, row, ">", INK);
            }
            center(&mut f, row, label, if pick == i { INK } else { LIGHT });
        }
        f.present(out)?;
        match key()? {
            KeyCode::Up => pick = (pick + 4) % 5,
            KeyCode::Down => pick = (pick + 1) % 5,
            KeyCode::Char('q') => return Ok(None),
            KeyCode::F(1) | KeyCode::Char('?') => help(out)?,
            KeyCode::Enter => match pick {
                0 => {
                    if let Some((net, path)) = world_menu::open(out, p, None)? {
                        return Ok(Some((net, Some(path))));
                    }
                }
                1 => {
                    if let Some(net) = join(out, p)? {
                        return Ok(Some((net, None)));
                    }
                }
                2 => {
                    edit(out, p)?;
                }
                3 => help(out)?,
                _ => return Ok(None),
            },
            _ => {}
        }
    }
}

#[test]
fn address_defaults_and_validation() {
    assert_eq!(address("127.0.0.1").unwrap().port(), 46000);
    assert_eq!(address("192.168.1.4:1234").unwrap().port(), 1234);
    assert!(address("300.0.0.1").is_none());
    assert!(address("10.0.0.1:0").is_none());
}
