use crate::{
    net::NetClient,
    world::{self, SAVES},
};
use crate::{profile::Profile, ui};
use crossterm::{event::KeyCode, style::Color};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Saves,
    Terrain,
    Name,
}

pub fn open(
    out: &mut impl Write,
    bg: &mut ui::Backdrop,
    player: &Profile,
    listen: bool,
) -> io::Result<Option<(NetClient, PathBuf)>> {
    if !Path::new(world::HOME).exists() {
        world::prepare(Path::new(world::HOME))?;
    }
    let mut saves = world::saves()?;
    let mut selected = 0usize;
    let mut templates: Vec<(String, String)> = Vec::new();
    let mut terrain = 0;
    let mut step = Step::Saves;
    let mut name = String::new();
    let mut replace = true;
    let mut error = String::new();
    loop {
        let mut f = bg.frame()?;
        let height = f.height().min(19);
        let (x, top) = ui::card(&mut f, height, "");
        let rows = height.saturating_sub(7).max(1);
        let (title, detail, items, index) = match step {
            Step::Saves => (
                "LOCAL WORLDS",
                if listen {
                    "Listen ON   /   LAN hosting"
                } else {
                    "Listen OFF   /   Private"
                },
                std::iter::once("+ New world".to_owned())
                    .chain(
                        saves
                            .iter()
                            .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned()),
                    )
                    .collect(),
                selected,
            ),
            Step::Terrain => (
                "NEW WORLD",
                "Choose a terrain",
                templates.iter().map(|t| t.0.clone()).collect::<Vec<_>>(),
                terrain,
            ),
            Step::Name => ("NEW WORLD", templates[terrain].0.as_str(), Vec::new(), 0),
        };
        f.text(x, top, title, ui::ACCENT);
        f.text(x, top + 1, detail, ui::MUTED);
        let first = (index + 1).saturating_sub(rows);
        for (i, label) in items.iter().enumerate().skip(first).take(rows) {
            let y = top + 3 + i - first;
            if i == index {
                f.stripe(x, y, 54, ui::PANEL);
                f.text(x, y, &format!("> {label}"), Color::Yellow);
            } else {
                f.text(x, y, &format!("  {label}"), Color::White);
            }
        }
        if step == Step::Name {
            let color = if replace { ui::GOLD } else { ui::LIGHT };
            f.text(x, top + 3, &format!("Name  {name}_"), color);
        }
        f.text(x, top + rows + 3, &error, Color::Red);
        let hint = match step {
            Step::Saves => "Up/Down or j/k   Enter open   Esc back",
            Step::Terrain => "Up/Down or j/k   Enter next   Esc back",
            Step::Name => "Type name   Enter create   Esc back",
        };
        f.text(x, top + rows + 4, hint, ui::ACCENT);
        f.present(out)?;

        let key = ui::key()?;
        if key != KeyCode::Null {
            error.clear();
        }
        if step == Step::Name {
            match key {
                KeyCode::Esc => step = Step::Terrain,
                KeyCode::Backspace => {
                    name.pop();
                    replace = false;
                }
                KeyCode::Char(c) if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' ') => {
                    if replace {
                        name.clear();
                        replace = false;
                    }
                    if name.len() < 32 {
                        name.push(c);
                    }
                }
                KeyCode::Enter => {
                    match world::create(Path::new(SAVES), name.trim(), &templates[terrain].1) {
                        Ok(path) => {
                            saves.push(path.clone());
                            selected = saves.len();
                            step = Step::Saves;
                            match start(player, listen, &path) {
                                Ok(net) => return Ok(Some((net, path))),
                                Err(e) => error = e.to_string(),
                            }
                        }
                        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                            error = "Name already in use".into();
                        }
                        Err(e) => error = e.to_string(),
                    }
                }
                _ => {}
            }
            continue;
        }
        let count = items.len();
        let cursor = if step == Step::Saves {
            &mut selected
        } else {
            &mut terrain
        };
        match ui::nav(key) {
            KeyCode::Up => *cursor = (index + count - 1) % count,
            KeyCode::Down => *cursor = (index + 1) % count,
            KeyCode::Esc if step == Step::Terrain => step = Step::Saves,
            KeyCode::Esc => return Ok(None),
            KeyCode::Enter if step == Step::Terrain => {
                name = world::default_name(Path::new(SAVES));
                replace = true;
                step = Step::Name;
            }
            KeyCode::Enter if selected == 0 => match world::templates() {
                Ok(list) => {
                    templates = list;
                    terrain = 0;
                    step = Step::Terrain;
                }
                Err(e) => error = e.to_string(),
            },
            KeyCode::Enter => {
                let path = saves[selected - 1].clone();
                match start(player, listen, &path) {
                    Ok(net) => return Ok(Some((net, path))),
                    Err(e) => error = e.to_string(),
                }
            }
            _ => {}
        }
    }
}

fn start(player: &Profile, listen: bool, path: &Path) -> io::Result<NetClient> {
    let file = path
        .to_str()
        .ok_or_else(|| io::Error::other("Invalid filename"))?;
    NetClient::host(player, listen, file)
}
