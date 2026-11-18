use crate::{core::{Framebuffer, Ray}, game::{Camera, INTERACTION_DIST, Scene, self}};
use glam::DVec3;
use termion::color;

pub mod aabb;
pub mod texture;

pub use aabb::Aabb;
pub use texture::Texture;

fn raytrace(
    ray: Ray,
    scene: &Scene,
    textures: &[Texture],
    cam_pos: DVec3,
    cam_dir: DVec3,
) -> Option<(char, DVec3)> {
    let range = (0.0, f64::INFINITY);
    scene.aabb().intersect(ray, range)?;

    if let Some((blk, attrib)) = game::raycast(ray, scene, range.1) {
        let hl_attrib = game::raycast(Ray::new(cam_pos, cam_dir), scene, INTERACTION_DIST);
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
        None
    }
}

pub fn render_scene(fb: &mut Framebuffer, scene: &Scene, textures: &[Texture], cam: &Camera) {
    let cam_dir = cam.dir();
    for y in 0..fb.height() {
        for x in 0..fb.width() {
            let ray = cam.ray(x, y);
            if let Some((glyph, color)) = raytrace(ray, scene, textures, cam.pos, cam_dir) {
                let r = (color.x * 255.0).round() as u8;
                let g = (color.y * 255.0).round() as u8;
                let b = (color.z * 255.0).round() as u8;
                fb.write(x, y, glyph, color::Rgb(r, g, b));
            }
        }
    }
}


