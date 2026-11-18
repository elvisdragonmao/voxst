use glam::DVec3;
use std::{
    error::Error,
    io::{self, Read, Write},
    thread,
    time::Duration,
};
use termion::{color, cursor, raw::IntoRawMode};

pub mod client;
pub mod core;
pub mod game;
pub mod render;

use core::{Framebuffer, Ray, Timer};
use game::{Camera, Scene, TextureLoader};

pub fn run(width: usize, height: usize) -> Result<(), Box<dyn Error>> {
    let mut fb = framebuffer(width, height)?;
    let mut stdin = io::BufReader::new(termion::async_stdin());
    let mut tex_loader = TextureLoader::new();
    tex_loader.load("assets/textures")?;

    let mut cam = Camera {
        pos: DVec3::new(0.0, 3.0, 5.0),
        yaw: 0.0f64,
        pitch: 0.0f64,
        width,
        height,
    };

    let mut timer = Timer::new();
    let mut scene = Scene::new();
    let mut blk_idx = 0;
    with_terminal(|stdout| {
        'game_loop: loop {
            timer.update();
            for c in stdin.by_ref().bytes() {
                let c = c?;
                match c {
                    // quit
                    b'q' | 3 => break 'game_loop,
                    // wildcard
                    _ => game::handle_input(c, &mut scene, &mut cam, timer.delta(), &mut blk_idx),
                }
            }
            cam.pitch = cam.pitch.clamp(-89.0, 89.0);

            let dbg_msg = format!(
                "x = {:.2}, y = {:.2}, z = {:.2}, yaw = {:.2}, pitch = {:.2}, blk_idx = {blk_idx}",
                cam.pos.x, cam.pos.y, cam.pos.z, cam.yaw, cam.pitch
            );

            fb.clear();
            render::render_scene(&mut fb, &scene, tex_loader.textures(), &cam);
            for (i, c) in dbg_msg.chars().take(width).enumerate() {
                fb.write(i, 0, c, color::Rgb(255, 255, 255));
            }
            fb.write(width / 2, height / 2, '+', color::Rgb(255, 255, 255));
            fb.present(stdout)?;

            let ten_millis = Duration::from_millis(10);
            thread::sleep(ten_millis);
        }
        Ok(())
    })
}

fn framebuffer(width: usize, height: usize) -> io::Result<Framebuffer> {
    if width == 0 || height == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Terminal has no drawable cells",
        ));
    }
    let mut fb = Framebuffer::new(width, height);
    for y in 0..fb.height() {
        for x in 0..fb.width() {
            let alpha = y as f64 / fb.height().saturating_sub(1).max(1) as f64;
            fb.write_bg(
                x,
                y,
                color::Rgb(
                    ((1.0 - alpha) * 102.0 + alpha * 41.0).round() as u8,
                    ((1.0 - alpha) * 102.0 + alpha * 0.0).round() as u8,
                    ((1.0 - alpha) * 153.0 + alpha * 94.0).round() as u8,
                ),
            );
        }
    }

    Ok(fb)
}

fn with_terminal(
    run: impl FnOnce(&mut dyn Write) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let mut stdout = io::stdout().lock().into_raw_mode()?;
    write!(stdout, "{}", cursor::Hide)?;
    let result = run(&mut stdout);
    let restore = write!(
        stdout,
        "{}{}{}\r\n",
        color::Bg(color::Reset),
        color::Fg(color::Reset),
        cursor::Show
    )
    .and_then(|()| stdout.flush());
    result?;
    restore?;
    Ok(())
}
