use crate::{
    net::NetClient,
    world::{self, SAVES},
};
use crate::{profile::Profile, ui};
use crossterm::{
    event::{self, Event, KeyCode},
    style::Color,
};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

pub fn open(
    out: &mut impl Write,
    player: &Profile,
    listen: bool,
) -> io::Result<Option<(NetClient, PathBuf)>> {
    if !Path::new(world::HOME).exists() {
        world::prepare(Path::new(world::HOME))?;
    }
    let mut saves = world::saves()?;
    let mut selected = 0usize;
    let mut templates: Vec<(String, String)> = Vec::new();
    let mut creating = false;
    let mut name = String::new();
    let mut error = String::new();
    let mut terrain = 0;
    loop {
        let mut f = ui::backdrop()?;
        let height = f.height().min(19);
        let (x, top) = ui::card(&mut f, height, "");
        let rows = height.saturating_sub(7).max(1);
        let mut line = |row: usize, text: &str, color| -> io::Result<()> {
            if color == Color::Yellow {
                f.stripe(x, top + row, 54, ui::PANEL);
            }
            f.text(x, top + row, text, color);
            Ok(())
        };
        let (count, index) = if creating {
            line(0, "NEW WORLD", ui::ACCENT)?;
            line(1, &format!("Name: {name}_"), Color::White)?;
            (templates.len(), terrain)
        } else {
            line(0, "LOCAL WORLDS", ui::ACCENT)?;
            line(
                1,
                if listen {
                    "Listen ON   /   LAN hosting"
                } else {
                    "Listen OFF   /   Private"
                },
                ui::MUTED,
            )?;
            (saves.len() + 1, selected)
        };
        let first = (index + 1).saturating_sub(rows);
        for i in first..count.min(first + rows) {
            let label = if creating {
                templates[i].0.clone()
            } else if i == 0 {
                "+ New world".to_owned()
            } else {
                saves[i - 1]
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            };
            let (prefix, color) = if i == index {
                ("> ", Color::Yellow)
            } else {
                ("  ", Color::White)
            };
            line(3 + i - first, &format!("{prefix}{label}"), color)?;
        }
        line(rows + 3, &error, Color::Red)?;
        line(
            rows + 4,
            if creating {
                "Up/Down terrain   Enter create   Esc back"
            } else {
                "Up/Down select    Enter open     Esc back"
            },
            ui::ACCENT,
        )?;
        f.present(out)?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind.is_release() {
            continue;
        }
        let cursor = if creating {
            &mut terrain
        } else {
            &mut selected
        };
        error.clear();
        match key.code {
            KeyCode::Esc if creating => {
                name.clear();
                terrain = 0;
                creating = false;
            }
            KeyCode::Esc => return Ok(None),
            KeyCode::Up | KeyCode::Down | KeyCode::Enter if count == 0 => {}
            KeyCode::Up => *cursor = (index + count - 1) % count,
            KeyCode::Down => *cursor = (index + 1) % count,
            KeyCode::Enter if !creating && selected == 0 => match world::templates() {
                Ok(list) => {
                    templates = list;
                    creating = true;
                    terrain = 0;
                }
                Err(e) => error = e.to_string(),
            },
            KeyCode::Backspace if creating => {
                name.pop();
            }
            KeyCode::Char(c)
                if creating
                    && name.len() < 32
                    && (c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
            {
                name.push(c)
            }
            KeyCode::Enter => {
                let path = if creating {
                    match world::create(Path::new(SAVES), &name, &templates[terrain].1) {
                        Ok(path) => {
                            saves.push(path.clone());
                            selected = saves.len();
                            creating = false;
                            name.clear();
                            path
                        }
                        Err(e) => {
                            error = if e.kind() == io::ErrorKind::AlreadyExists {
                                "Name already in use".into()
                            } else {
                                e.to_string()
                            };
                            continue;
                        }
                    }
                } else {
                    saves[selected - 1].clone()
                };
                let Some(file) = path.to_str() else {
                    error = "Invalid filename".into();
                    continue;
                };
                match NetClient::connect(
                    "127.0.0.1",
                    0,
                    player,
                    Some(if listen { "0.0.0.0" } else { "127.0.0.1" }),
                    file,
                ) {
                    Ok(net) => return Ok(Some((net, path))),
                    Err(e) => error = e.to_string(),
                }
            }
            _ => {}
        }
    }
}
