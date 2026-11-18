mod protocol;
mod session;

use self::session::{Session, Sync};
use crate::{
    core::{Ray, Timer},
    game::{Camera, INTERACTION_DIST, NUM_BLOCKS, TextureLoader, raycast::raycast_grid},
    render,
};
use glam::DVec3;
use std::{
    error::Error,
    io::{self, Read, Write},
    thread,
    time::{Duration, Instant},
};
use termion::{clear, color, cursor};
use unicode_width::UnicodeWidthChar;

const MOVE_HOLD: Duration = Duration::from_millis(140);
const MOVE_KEYS: &[u8; 6] = b"wsad '";

pub fn run(width: usize, height: usize, address: &str, name: &str) -> Result<(), Box<dyn Error>> {
    let mut camera = Camera {
        pos: DVec3::ZERO,
        yaw: 0.0,
        pitch: 0.0,
        width,
        height,
    };
    let mut world = Session::connect(address, name, &mut camera)?;
    let mut textures = TextureLoader::new();
    textures.load("assets/textures")?;
    let mut fb = crate::framebuffer(width, height)?;
    let mut stdin = io::BufReader::new(termion::async_stdin());
    let mut timer = Timer::new();
    let mut movement = [None; 6];
    let mut chat = None;
    let mut selected = 0;
    let mut resynced = false;

    crate::with_terminal(|stdout| {
        loop {
            timer.update();
            let mut reconnect = world.poll(&mut camera)? == Sync::Reconnect;
            if reconnect {
                if resynced {
                    return Err(protocol::invalid(
                        "World updates are out of order after reconnect",
                    )
                    .into());
                }
                resynced = true;
            }

            let now = Instant::now();
            if !reconnect {
                for byte in stdin.by_ref().bytes().take(512) {
                    let byte = byte?;
                    if byte == 3 {
                        return Ok(());
                    }
                    if let Some(draft) = chat.as_mut() {
                        if review_chat(draft, byte, &mut world)? {
                            chat = None;
                        }
                        continue;
                    }

                    if let Some(index) = MOVE_KEYS.iter().position(|&key| key == byte) {
                        movement[index] = Some(now + MOVE_HOLD);
                        continue;
                    }

                    let turn = timer.delta().min(0.1) * 90.0;
                    match byte {
                        b'q' => return Ok(()),
                        b'p' => {
                            reconnect = true;
                            resynced = false;
                            break;
                        }
                        b't' => {
                            chat = Some(ChatDraft::default());
                            movement.fill(None);
                        }
                        b'h' => camera.yaw += turn,
                        b'l' => camera.yaw -= turn,
                        b'j' => camera.pitch = (camera.pitch - turn).max(-89.0),
                        b'k' => camera.pitch = (camera.pitch + turn).min(89.0),
                        b'=' => selected = (selected + 1) % NUM_BLOCKS,
                        b'-' => selected = (selected + NUM_BLOCKS - 1) % NUM_BLOCKS,
                        b'c' | b'x' => {
                            if let Some((block, hit)) = raycast_grid(
                                Ray::new(camera.pos, camera.dir()),
                                &world.scene,
                                INTERACTION_DIST,
                            ) {
                                if byte == b'c' {
                                    world.edit(
                                        block.pos() + hit.n.as_ivec3(),
                                        Some(selected),
                                        &camera,
                                    )?;
                                } else {
                                    world.edit(block.pos(), None, &camera)?;
                                }
                            } else {
                                world.status = "No block in range".into();
                            }
                        }
                        _ => (),
                    }
                }
            }

            if reconnect {
                // Drop the old TCP session before asking the server for a fresh snapshot.
                drop(world);
                write_row(stdout, 1, width, "Reconnecting...")?;
                stdout.flush()?;
                world = Session::connect(address, name, &mut camera)?;
                movement.fill(None);
                chat = None;
                continue;
            }

            let mask = movement
                .iter()
                .enumerate()
                .fold(0, |mask, (index, deadline)| {
                    if deadline.is_some_and(|end| now < end) {
                        mask | (1 << index)
                    } else {
                        mask
                    }
                });
            world.input(now, mask, &camera)?;
            world.flush()?;

            fb.clear();
            render::render_online(
                &mut fb,
                &world.scene,
                textures.textures(),
                &camera,
                world.remote_positions(),
            );
            fb.write(width / 2, height / 2, '+', color::Rgb(255, 255, 255));
            fb.present(stdout)?;

            write_row(stdout, 1, width, &world.hud(selected))?;
            if height >= 3 {
                write_row(stdout, 2, width, &world.status)?;
            }
            let chat_row = chat.is_some() && height >= 3;
            let history_end = height - usize::from(chat_row);
            let history_rows = history_end.saturating_sub(2).min(world.history.len());
            for (line, row) in world
                .history
                .iter()
                .rev()
                .take(history_rows)
                .zip((1..=history_end).rev())
            {
                write_row(stdout, row, width, line)?;
            }
            if let Some(draft) = chat.as_ref().filter(|_| chat_row) {
                let tail = fit(&draft.text, width.saturating_sub(7), true);
                write_row(stdout, height, width, &format!("Chat> {tail}"))?;
            }

            stdout.flush()?;
            thread::sleep(Duration::from_millis(10));
        }
    })
}

#[derive(Default)]
struct ChatDraft {
    text: String,
    incomplete: Vec<u8>,
}

impl ChatDraft {
    fn push(&mut self, byte: u8) {
        self.incomplete.push(byte);
        match std::str::from_utf8(&self.incomplete) {
            Ok(decoded) => {
                if self.text.len() + decoded.len() <= protocol::CHAT_LIMIT
                    && decoded.chars().all(protocol::is_text_char)
                {
                    self.text.push_str(decoded);
                }
                self.incomplete.clear();
            }
            Err(error) if error.error_len().is_some() => {
                let had_prefix = self.incomplete.len() > 1;
                self.incomplete.clear();
                if had_prefix {
                    self.push(byte);
                }
            }
            Err(_) => (),
        }
    }
}

fn review_chat(draft: &mut ChatDraft, byte: u8, world: &mut Session) -> io::Result<bool> {
    match byte {
        27 => return Ok(true),
        b'\r' | b'\n' => {
            if !draft.text.is_empty() {
                world.chat(&draft.text)?;
            }
            return Ok(true);
        }
        8 | 127 => {
            if draft.incomplete.is_empty() {
                draft.text.pop();
            }
            draft.incomplete.clear();
        }
        b if b >= 32 => draft.push(b),
        _ => (),
    }
    Ok(false)
}

fn write_row(out: &mut dyn Write, row: usize, width: usize, text: &str) -> io::Result<()> {
    // Leave the last column unused to avoid wrapping a HUD line.
    write!(
        out,
        "{}{}{}{}{}",
        cursor::Goto(1, row as u16),
        color::Bg(color::Black),
        color::Fg(color::White),
        clear::CurrentLine,
        fit(text, width.saturating_sub(1), false),
    )
}

fn fit(text: &str, max: usize, tail: bool) -> &str {
    let mut remaining = max;
    let mut fits = |character: char| {
        let width = character.width().unwrap_or(0);
        if width > remaining {
            false
        } else {
            remaining -= width;
            true
        }
    };
    if tail {
        let start = text
            .char_indices()
            .rev()
            .find(|&(_, c)| !fits(c))
            .map_or(0, |(index, c)| index + c.len_utf8());
        &text[start..]
    } else {
        let end = text
            .char_indices()
            .find(|&(_, c)| !fits(c))
            .map_or(text.len(), |(index, _)| index);
        &text[..end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_keeps_complete_utf8_and_fits_wide_characters() {
        let mut draft = ChatDraft::default();
        for byte in "你好".bytes() {
            draft.push(byte);
        }
        for byte in [0xe4, b'a', 0x1b] {
            draft.push(byte);
        }
        assert_eq!(draft.text, "你好a");
        assert_eq!(fit(&draft.text, 3, false), "你");
        assert_eq!(fit(&draft.text, 3, true), "好a");
    }
}
