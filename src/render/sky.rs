use super::{Cell, Framebuffer, SUBSAMPLES, parallel_rows};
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
const WAVE_SIZE: f64 = 1.5;
const BANDS: f64 = 24.0;

pub fn to_color(c: DVec3) -> Color {
    let c = c.round();
    Color::Rgb {
        r: c.x as u8,
        g: c.y as u8,
        b: c.z as u8,
    }
}

fn band(v: f64) -> f64 {
    (v * BANDS).round() / BANDS
}

fn is_cloud(x: f64, z: f64) -> bool {
    let (x, z) = ((x / 6.0).floor(), (z / 6.0).floor());
    (x * 0.9).sin() + (z * 1.1).cos() + (x * 0.4 - z * 0.7).sin() > 1.0
}

fn is_wave(x: f64, z: f64) -> bool {
    let (x, z) = (
        (x / WAVE_SIZE).floor() as i64,
        (z / WAVE_SIZE).floor() as i64,
    );
    (x + z * 3).rem_euclid(7) < 2 && (x * 5 + z).rem_euclid(3) != 0
}

fn sample(ray: Ray, steps: [DVec3; 2]) -> Cell {
    let dir = ray.dir().normalize();
    let slope = band(dir.y.abs().sqrt());
    let up = dir.y >= 0.0;
    let base = if up {
        HORIZON.lerp(ZENITH, slope)
    } else {
        SHALLOW.lerp(DEEP, slope)
    };
    let mut cell = Cell {
        glyph: ' ',
        color: base,
        fill: base,
    };

    let height = if up { CLOUD_HEIGHT } else { SEA_HEIGHT } - ray.orig().y;
    let dist = height / dir.y;
    if !(0.0..VIEW_DIST).contains(&dist) {
        return cell;
    }
    let fade = 1.0 - dist / VIEW_DIST;
    let at = |dir: DVec3| ray.orig() + dir * (height / dir.y);
    if up {
        let covered = SUBSAMPLES
            .iter()
            .filter(|(dx, dy)| {
                let dir = ray.dir() + steps[0] * *dx + steps[1] * *dy;
                let pos = at(dir);
                dir.y > 0.0 && is_cloud(pos.x, pos.z)
            })
            .count();
        let coverage = covered as f64 / SUBSAMPLES.len() as f64;
        cell.fill = base.lerp(CLOUD, band(fade) * 0.7 * coverage);
    } else {
        let pos = at(ray.dir());
        let size = steps.map(|step| (at(ray.dir() + step) - pos).abs().max_element());
        let detail = (2.0 - size[0].max(size[1]) / WAVE_SIZE).clamp(0.0, 1.0);
        if is_wave(pos.x, pos.z) && detail > 0.0 {
            cell.glyph = '~';
            cell.color = base.lerp(WAVE, fade * detail * 0.8);
        }
    }
    cell
}

pub fn render_sky(fb: &mut Framebuffer, cam: &Camera) {
    let width = fb.width();
    let orig = cam.ray_at(0.0, 0.0).dir();
    let steps = [
        cam.ray_at(1.0, 0.0).dir() - orig,
        cam.ray_at(0.0, 1.0).dir() - orig,
    ];
    let blank = Cell {
        glyph: ' ',
        color: DVec3::ZERO,
        fill: DVec3::ZERO,
    };
    let mut cells = vec![blank; width * fb.height()];
    parallel_rows(&mut cells, width, |y, row| {
        for (x, cell) in row.iter_mut().enumerate() {
            *cell = sample(cam.ray(x, y), steps);
        }
    });
    for (i, cell) in cells.into_iter().enumerate() {
        fb.write_bg(i % width, i / width, to_color(cell.fill));
        fb.write(i % width, i / width, cell.glyph, to_color(cell.color));
    }
}

#[test]
fn sky_is_above_and_sea_is_below_from_any_position() {
    for orig in [DVec3::ZERO, DVec3::new(-30.0, 22.0, 30.0)] {
        for (y, brighter_than_sea) in [(1.0, true), (0.1, true), (-0.1, false), (-1.0, false)] {
            let ray = Ray::new(orig, DVec3::new(0.3, y, 0.2));
            let fill = sample(ray, [DVec3::ZERO; 2]).fill;
            assert_eq!(fill.x > 32.0, brighter_than_sea);
        }
    }
}
