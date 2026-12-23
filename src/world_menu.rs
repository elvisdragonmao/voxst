use crate::{
    net::NetClient,
    world::{self, SAVES, TERRAINS},
};
use crossterm::{
    cursor::MoveTo,
    event::{self, Event, KeyCode},
    queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

pub fn open(
    out: &mut impl Write,
    width: usize,
    height: usize,
    player: &str,
    current: Option<&Path>,
) -> io::Result<Option<(NetClient, PathBuf)>> {
    let mut saves = world::saves()?;
    let mut selected = saves
        .iter()
        .position(|s| Some(s.as_path()) == current)
        .unwrap_or(0);
    let mut creating = false;
    let mut name = String::new();
    let mut error = String::new();
    let mut terrain = 0;
    loop {
        queue!(out, ResetColor, Clear(ClearType::All))?;
        let x = width.saturating_sub(60) / 2;
        let mut line = |row: usize, text: &str, color| -> io::Result<()> {
            if row < height {
                let clipped: String = text
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(width.saturating_sub(x + 1))
                    .collect();
                queue!(
                    out,
                    MoveTo(x as u16, row as u16),
                    SetForegroundColor(color),
                    Print(clipped)
                )?;
            }
            Ok(())
        };
        let rows = height.saturating_sub(7).max(1);
        let (count, index) = if creating {
            line(0, "NEW WORLD", Color::Cyan)?;
            line(1, &format!("Name: {name}_"), Color::White)?;
            (TERRAINS.len(), terrain)
        } else {
            line(0, "LOCAL WORLDS     [N] New world", Color::Cyan)?;
            line(
                1,
                if current.is_some() {
                    "Switching closes the current hosted session."
                } else {
                    "Opening a local world leaves the server."
                },
                Color::DarkGrey,
            )?;
            (saves.len(), selected)
        };
        if count == 0 {
            line(3, "No saves yet. Press N to create a world.", Color::Yellow)?;
        }
        let first = (index + 1).saturating_sub(rows);
        for i in first..count.min(first + rows) {
            let label = if creating {
                TERRAINS[i].1.to_owned()
            } else {
                let path = &saves[i];
                let active = if Some(path.as_path()) == current {
                    "  [playing]"
                } else {
                    ""
                };
                format!("{}{active}", path.file_stem().unwrap().to_string_lossy())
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
                "Up/Down select    Enter open     Esc resume"
            },
            Color::Cyan,
        )?;
        out.flush()?;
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
            KeyCode::Char('n' | 'N') if !creating => creating = true,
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
                    match world::create(Path::new(SAVES), &name, TERRAINS[terrain].0) {
                        Ok(path) => {
                            saves.push(path.clone());
                            selected = saves.len() - 1;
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
                    saves[selected].clone()
                };
                if Some(path.as_path()) == current {
                    return Ok(None);
                }
                let Some(file) = path.to_str() else {
                    error = "Invalid filename".into();
                    continue;
                };
                match NetClient::connect("127.0.0.1", 0, player, Some("127.0.0.1"), file) {
                    Ok(net) => return Ok(Some((net, path))),
                    Err(e) => error = e.to_string(),
                }
            }
            _ => {}
        }
    }
}
