use glam::DVec3;
use std::{
    error::Error,
    io::{self, Read, Write},
    thread,
    time::Duration,
};
use termion::{color, cursor, raw::IntoRawMode};

pub mod core;
pub mod game;
pub mod render;

use core::{Framebuffer, Ray, Timer};
use game::{Camera, Scene, TextureLoader};

pub fn run(width: usize, height: usize) -> Result<(), Box<dyn Error>> {
    let mut stdout = io::stdout()
        .lock()
        .into_raw_mode()
        .expect("unable to switch stdout to raw mode");
    let mut stdin = termion::async_stdin();
    write!(stdout, "{}", cursor::Hide)?;

    let mut fb = Framebuffer::new(width, height);
    for y in 0..fb.height() {
        for x in 0..fb.width() {
            let alpha = y as f64 / (fb.height() - 1) as f64;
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
    'game_loop: loop {
        timer.update();
        for c in stdin.by_ref().bytes() {
            let c = c?;
            match c {
                // quit
                b'q' => break 'game_loop,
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
        for (i, c) in dbg_msg.chars().enumerate() {
            fb.write(i, 0, c, color::Rgb(255, 255, 255));
        }
        fb.write(width / 2, height / 2, '+', color::Rgb(255, 255, 255));
        fb.present(&mut stdout)?;

        let ten_millis = Duration::from_millis(10);
        thread::sleep(ten_millis);
    }

    write!(stdout, "{}", cursor::Show)?;
    Ok(())
}
