use crate::{
    core::{Attributes, Ray},
    game::{self, Block, Camera, INTERACTION_DIST, Scene},
};
use crossterm::style::Color;
use glam::DVec3;
use std::collections::HashMap;

pub mod aabb;
pub mod framebuffer;
pub mod texture;

pub use aabb::Aabb;
pub use framebuffer::Framebuffer;
pub use texture::Texture;

const PLAYER_COLORS: &[DVec3] = &[
    DVec3::new(1.0, 0.35, 0.35),
    DVec3::new(0.35, 0.78, 1.0),
    DVec3::new(0.39, 0.94, 0.47),
    DVec3::new(1.0, 0.82, 0.31),
    DVec3::new(0.78, 0.47, 1.0),
    DVec3::new(1.0, 0.55, 0.24),
    DVec3::new(0.31, 0.94, 0.86),
    DVec3::new(1.0, 0.47, 0.75),
];

fn player_color(id: usize) -> DVec3 {
    PLAYER_COLORS[id % PLAYER_COLORS.len()]
}

fn raytrace(
    ray: Ray,
    scene: &Scene,
    textures: &[Texture],
    hl_attrib: Option<(Block, Attributes)>,
) -> Option<(char, DVec3)> {
    let mut range = (0.01, f64::INFINITY);
    let mut result = None;
    for player in scene.players() {
        if let Some(attrib) = player.aabb().intersect(ray, range) {
            range.1 = attrib.t;
            result = Some(('@', player_color(player.id())));
        }
    }

    if let Some((blk, attrib)) = game::raycast(ray, scene, range) {
        if let Some((hl_blk, hl_attrib)) = hl_attrib
            && hl_blk.pos() == blk.pos()
            && hl_attrib.n == attrib.n
        {
            return Some(('*', DVec3::new(0.8, 0.8, 0.8)));
        }

        let (glyph, color) = textures[blk.tex_idx(attrib.n)].sample(attrib.uv);
        let color = DVec3::new(color.0 as f64, color.1 as f64, color.2 as f64) / 255.0;

        let light_dir = DVec3::new(25.0, 50.0, -25.0) - ray.at(attrib.t);
        let color = color * (attrib.n.dot(light_dir.normalize()).max(0.0) + 0.3);

        Some((glyph, color))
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
            if let Some((glyph, color)) = raytrace(ray, scene, textures, hl_attrib) {
                let r = (color.x * 255.0).round() as u8;
                let g = (color.y * 255.0).round() as u8;
                let b = (color.z * 255.0).round() as u8;
                fb.write(x, y, glyph, Color::Rgb { r, g, b });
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
            let c = player_color(player.id());
            let color = Color::Rgb {
                r: (c.x * 255.0).round() as u8,
                g: (c.y * 255.0).round() as u8,
                b: (c.z * 255.0).round() as u8,
            };
            let start_x = sx.saturating_sub(label.len() / 2);
            for (i, ch) in label.chars().enumerate() {
                if start_x + i < fb.width() {
                    fb.write(start_x + i, sy, ch, color);
                }
            }
        }
    }
}
