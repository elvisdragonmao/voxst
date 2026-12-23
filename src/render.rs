use crate::{
    core::{Attributes, Ray},
    game::{self, Block, Camera, INTERACTION_DIST, Scene},
};
use crossterm::style::Color;
use glam::DVec3;
use std::collections::HashMap;

pub mod aabb;
pub mod framebuffer;
pub mod sky;
pub mod texture;

pub use aabb::Aabb;
pub use framebuffer::Framebuffer;
pub use sky::render_sky;
pub use texture::Texture;

fn player_color(color: usize) -> DVec3 {
    DVec3::from_array(crate::profile::PALETTE[color].1.map(f64::from)) / 255.0
}

const SHADE: DVec3 = DVec3::new(14.0, 16.0, 34.0);

struct Sample {
    glyph: char,
    color: DVec3,
    fill: DVec3,
}

impl Sample {
    fn haze(mut self, dist: f64) -> Self {
        let haze = sky::band(((dist - 20.0) / 140.0).clamp(0.0, 0.4));
        self.color = self.color.lerp(sky::HORIZON, haze);
        self.fill = self.fill.lerp(sky::HORIZON, haze);
        self
    }
}

fn raytrace(
    ray: Ray,
    scene: &Scene,
    textures: &[Texture],
    hl_attrib: Option<(Block, Attributes)>,
) -> Option<Sample> {
    let mut range = (0.01, f64::INFINITY);
    let mut result = None;
    for player in scene.players() {
        if let Some(attrib) = player.aabb().intersect(ray, range) {
            range.1 = attrib.t;
            let color = player_color(player.color) * 255.0;
            result = Some(Sample {
                glyph: '@',
                color,
                fill: color * 0.35,
            });
        }
    }

    if let Some((blk, attrib)) = game::raycast(ray, scene, range) {
        if let Some((hl_blk, hl_attrib)) = hl_attrib
            && hl_blk.pos() == blk.pos()
            && hl_attrib.n == attrib.n
        {
            return Some(Sample {
                glyph: '*',
                color: DVec3::splat(204.0),
                fill: DVec3::splat(80.0),
            });
        }

        let texture = &textures[blk.tex_idx(attrib.n)];
        let (glyph, color) = texture.sample(attrib.uv);
        let color = DVec3::new(color.0 as f64, color.1 as f64, color.2 as f64);

        let light_dir = DVec3::new(25.0, 50.0, -25.0) - ray.at(attrib.t);
        let light = attrib.n.dot(light_dir.normalize()).max(0.0);
        let shade = SHADE * (1.0 - sky::band(light));
        let sample = Sample {
            glyph,
            color: (color * (light * 0.8 + 0.5) + shade).min(DVec3::splat(255.0)),
            fill: texture.tone(attrib.uv) * (sky::band(light) * 0.3 + 0.2) + shade * 0.6,
        };

        Some(sample.haze(attrib.t * ray.dir().length()))
    } else {
        result
    }
}

pub fn render_scene(
    fb: &mut Framebuffer,
    scene: &Scene,
    textures: &[Texture],
    cam: &Camera,
    player_names: &HashMap<usize, String>,
) {
    let hl_attrib = game::raycast(
        Ray::new(cam.orig(), cam.dir()),
        scene,
        (0.01, INTERACTION_DIST),
    );
    for y in 0..fb.height() {
        for x in 0..fb.width() {
            let ray = cam.ray(x, y);
            if let Some(sample) = raytrace(ray, scene, textures, hl_attrib) {
                fb.write(x, y, sample.glyph, sky::to_color(sample.color));
                fb.write_bg(x, y, sky::to_color(sample.fill));
            }
        }
    }

    for player in scene.players() {
        let aabb = player.aabb();
        let cx = (aabb.min().x + aabb.max().x) * 0.5;
        let cz = (aabb.min().z + aabb.max().z) * 0.5;

        let target = DVec3::new(cx, aabb.max().y - 0.1, cz);
        let to_target = target - cam.orig();
        let dist = to_target.length();
        if dist > 0.01
            && game::raycast(Ray::new(cam.orig(), to_target / dist), scene, (0.01, dist)).is_some()
        {
            continue;
        }

        let head = DVec3::new(cx, aabb.max().y + 0.25, cz);
        if let Some((sx, sy)) = cam.project(head) {
            let label = player_names
                .get(&player.id())
                .map(String::as_str)
                .unwrap_or("Player");
            let c = player_color(player.color);
            let color = Color::Rgb {
                r: (c.x * 255.0).round() as u8,
                g: (c.y * 255.0).round() as u8,
                b: (c.z * 255.0).round() as u8,
            };
            let start_x = sx.saturating_sub(unicode_width::UnicodeWidthStr::width(label) / 2);
            fb.text(start_x, sy.saturating_sub(1), label, color);
        }
    }
}
