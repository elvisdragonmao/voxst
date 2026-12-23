use super::Framebuffer;
use crate::{core::Ray, game::Camera};
use crossterm::style::Color;
use glam::DVec3;

pub const HORIZON: DVec3 = DVec3::new(124.0, 116.0, 172.0);
const ZENITH: DVec3 = DVec3::new(36.0, 46.0, 112.0);
const CLOUD: DVec3 = DVec3::new(186.0, 184.0, 216.0);
const SHALLOW: DVec3 = DVec3::new(30.0, 70.0, 98.0);
const DEEP: DVec3 = DVec3::new(7.0, 18.0, 42.0);
const WAVE: DVec3 = DVec3::new(92.0, 158.0, 172.0);

const CLOUD_HEIGHT: f64 = 40.0;
const SEA_HEIGHT: f64 = -14.0;
const VIEW_DIST: f64 = 160.0;
const BANDS: f64 = 12.0;

pub fn to_color(c: DVec3) -> Color {
    let c = c.round();
    Color::Rgb {
        r: c.x as u8,
        g: c.y as u8,
        b: c.z as u8,
    }
}

pub fn band(v: f64) -> f64 {
    (v * BANDS).round() / BANDS
}

fn is_cloud(x: f64, z: f64) -> bool {
    let (x, z) = ((x / 6.0).floor(), (z / 6.0).floor());
    (x * 0.9).sin() + (z * 1.1).cos() + (x * 0.4 - z * 0.7).sin() > 1.0
}

fn is_wave(x: f64, z: f64) -> bool {
    let (x, z) = ((x / 1.5).floor() as i64, (z / 1.5).floor() as i64);
    (x + z * 3).rem_euclid(7) < 2 && (x * 5 + z).rem_euclid(3) != 0
}

fn sample(ray: Ray) -> (Color, Option<(char, Color)>) {
    let dir = ray.dir().normalize();
    let slope = band(dir.y.abs().sqrt());
    let up = dir.y >= 0.0;
    let base = if up {
        HORIZON.lerp(ZENITH, slope)
    } else {
        SHALLOW.lerp(DEEP, slope)
    };

    let height = if up { CLOUD_HEIGHT } else { SEA_HEIGHT };
    let dist = (height - ray.orig().y) / dir.y;
    if !(0.0..VIEW_DIST).contains(&dist) {
        return (to_color(base), None);
    }
    let pos = ray.orig() + dir * dist;
    let fade = band(1.0 - dist / VIEW_DIST);
    if up && is_cloud(pos.x, pos.z) {
        (to_color(base.lerp(CLOUD, fade * 0.7)), None)
    } else if !up && is_wave(pos.x, pos.z) {
        (
            to_color(base),
            Some(('~', to_color(base.lerp(WAVE, fade * 0.8)))),
        )
    } else {
        (to_color(base), None)
    }
}

pub fn render_sky(fb: &mut Framebuffer, cam: &Camera) {
    for y in 0..fb.height() {
        for x in 0..fb.width() {
            let (bg, detail) = sample(cam.ray(x, y));
            let (glyph, color) = detail.unwrap_or((' ', bg));
            fb.write_bg(x, y, bg);
            fb.write(x, y, glyph, color);
        }
    }
}

#[test]
fn sky_is_above_and_sea_is_below_from_any_position() {
    for orig in [DVec3::ZERO, DVec3::new(-30.0, 22.0, 30.0)] {
        for (y, brighter_than_sea) in [(1.0, true), (0.1, true), (-0.1, false), (-1.0, false)] {
            let (Color::Rgb { r, .. }, _) = sample(Ray::new(orig, DVec3::new(0.3, y, 0.2))) else {
                panic!("expected an RGB color");
            };
            assert_eq!(r > 32, brighter_than_sea);
        }
    }
}
