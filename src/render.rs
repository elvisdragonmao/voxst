use crate::{
    core::{Attributes, Framebuffer, Ray},
    game::{self, Block, Camera, INTERACTION_DIST, Scene},
};
use glam::{DVec3, IVec3};
use termion::color;

pub mod aabb;
pub mod texture;

pub use aabb::Aabb;
pub use texture::Texture;

type Cast = fn(Ray, &Scene, f64) -> Option<(Block, Attributes)>;

fn block_color(
    ray: Ray,
    block: Block,
    hit: Attributes,
    textures: &[Texture],
    highlighted: Option<(IVec3, DVec3)>,
) -> (char, color::Rgb) {
    if highlighted == Some((block.pos(), hit.n)) {
        return ('*', color::Rgb(204, 204, 204));
    }

    let (glyph, rgb) = textures[block.tex_idx(hit.n)].sample(hit.uv);
    let light_dir = DVec3::new(25.0, 50.0, -25.0) - ray.at(hit.t);
    let light = hit.n.dot(light_dir.normalize()).max(0.0) + 0.3;
    let channel = |value| (f64::from(value) * light).round() as u8;
    (
        glyph,
        color::Rgb(channel(rgb.0), channel(rgb.1), channel(rgb.2)),
    )
}

pub fn render_scene(fb: &mut Framebuffer, scene: &Scene, textures: &[Texture], cam: &Camera) {
    render(fb, scene, textures, cam, game::raycast, &[]);
}

pub(crate) fn render_online(
    fb: &mut Framebuffer,
    scene: &Scene,
    textures: &[Texture],
    cam: &Camera,
    players: impl Iterator<Item = DVec3>,
) {
    let players: Vec<_> = players
        .filter(|pos| pos.distance_squared(cam.pos) > 0.24 * 0.24)
        .map(|pos| {
            Aabb::new(
                pos - DVec3::new(0.24, 0.65, 0.24),
                pos + DVec3::new(0.24, 0.18, 0.24),
            )
        })
        .collect();
    render(
        fb,
        scene,
        textures,
        cam,
        game::raycast::raycast_grid,
        &players,
    );
}

fn render(
    fb: &mut Framebuffer,
    scene: &Scene,
    textures: &[Texture],
    cam: &Camera,
    cast: Cast,
    players: &[Aabb],
) {
    let highlight = cast(Ray::new(cam.pos, cam.dir()), scene, INTERACTION_DIST)
        .map(|(block, hit)| (block.pos(), hit.n));
    let bounds = scene.aabb();
    for y in 0..fb.height() {
        for x in 0..fb.width() {
            let ray = cam.ray(x, y);
            let hit = bounds
                .interval(ray, (0.0, f64::INFINITY))
                .and_then(|_| cast(ray, scene, f64::INFINITY));
            let depth = hit.as_ref().map_or(f64::INFINITY, |(_, attrs)| attrs.t);
            if players
                .iter()
                .any(|player| player.interval(ray, (0.0, depth)).is_some())
            {
                fb.write(x, y, '@', color::Rgb(112, 221, 255));
            } else if let Some((block, attrs)) = hit {
                let (glyph, rgb) = block_color(ray, block, attrs, textures, highlight);
                fb.write(x, y, glyph, rgb);
            }
        }
    }
}
