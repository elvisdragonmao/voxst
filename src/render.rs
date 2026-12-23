use crate::{
    core::{Attributes, Ray},
    game::{self, Block, Camera, INTERACTION_DIST, Scene},
};
use crossterm::style::Color;
use glam::{DVec2, DVec3, IVec3};
use std::{collections::HashMap, thread};

pub mod aabb;
pub mod framebuffer;
pub mod sky;
pub mod texture;

pub use aabb::Aabb;
pub use framebuffer::Framebuffer;
pub use sky::render_sky;
pub use texture::Texture;

const SHADE: DVec3 = DVec3::new(14.0, 16.0, 34.0);
const CREASE: f64 = 0.8;
const SUBSAMPLES: [(f64, f64); 8] = [
    (-0.25, -0.375),
    (0.25, -0.375),
    (-0.25, -0.125),
    (0.25, -0.125),
    (-0.25, 0.125),
    (0.25, 0.125),
    (-0.25, 0.375),
    (0.25, 0.375),
];
const QUADRANTS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

fn player_color(color: usize) -> DVec3 {
    DVec3::from_array(crate::profile::PALETTE[color].1.map(f64::from)) / 255.0
}

#[derive(Copy, Clone, PartialEq)]
enum Surface {
    Player(usize),
    Highlight,
    Block(usize, IVec3, i32),
}

#[derive(Copy, Clone)]
struct Sample {
    surface: Surface,
    glyph: char,
    color: DVec3,
    fill: DVec3,
}

impl Sample {
    fn haze(mut self, dist: f64) -> Self {
        let haze = ((dist - 20.0) / 140.0).clamp(0.0, 0.4);
        self.color = self.color.lerp(sky::HORIZON, haze);
        self.fill = self.fill.lerp(sky::HORIZON, haze);
        self
    }
}

#[derive(Copy, Clone)]
struct Cell {
    glyph: char,
    color: DVec3,
    fill: DVec3,
}

pub(crate) fn parallel_rows<T: Send>(
    cells: &mut [T],
    width: usize,
    render: impl Fn(usize, &mut [T]) + Sync,
) {
    let workers = thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let rows = (cells.len() / width).div_ceil(workers).max(1);
    thread::scope(|s| {
        for (i, chunk) in cells.chunks_mut(rows * width).enumerate() {
            let render = &render;
            s.spawn(move || {
                for (j, row) in chunk.chunks_mut(width).enumerate() {
                    render(i * rows + j, row);
                }
            });
        }
    });
}

struct Tracer<'a> {
    scene: &'a Scene,
    textures: &'a [Texture],
    highlight: Option<(Block, Attributes)>,
    steps: [DVec3; 2],
}

impl Tracer<'_> {
    fn footprint(&self, ray: Ray, attrib: &Attributes) -> DVec2 {
        let mut size = DVec3::ZERO;
        let plane = attrib.t * ray.dir().dot(attrib.n);
        for step in self.steps {
            let dir = ray.dir() + step;
            let t = plane / dir.dot(attrib.n);
            if !(t > 0.0 && t.is_finite()) {
                return DVec2::INFINITY;
            }
            size += (dir * t - ray.dir() * attrib.t).abs();
        }
        if attrib.n.x != 0.0 {
            DVec2::new(size.z, size.y)
        } else if attrib.n.y != 0.0 {
            DVec2::new(size.x, size.z)
        } else {
            DVec2::new(size.x, size.y)
        }
    }

    fn trace(&self, ray: Ray) -> Option<Sample> {
        let mut range = (0.01, f64::INFINITY);
        let mut result = None;
        for player in self.scene.players() {
            if let Some(attrib) = player.aabb().intersect(ray, range) {
                range.1 = attrib.t;
                let color = player_color(player.color) * 255.0;
                result = Some(Sample {
                    surface: Surface::Player(player.id()),
                    glyph: '@',
                    color,
                    fill: color * 0.35,
                });
            }
        }

        if let Some((blk, attrib)) = game::raycast(ray, self.scene, range) {
            if let Some((hl_blk, hl_attrib)) = self.highlight
                && hl_blk.pos() == blk.pos()
                && hl_attrib.n == attrib.n
            {
                return Some(Sample {
                    surface: Surface::Highlight,
                    glyph: '*',
                    color: DVec3::splat(204.0),
                    fill: DVec3::splat(80.0),
                });
            }

            let tex_idx = blk.tex_idx(attrib.n);
            let texture = &self.textures[tex_idx];
            let footprint = self.footprint(ray, &attrib);
            let (glyph, color) = texture.sample(attrib.uv, footprint);
            let (_, tone) = texture.sample(attrib.uv, footprint.max(DVec2::new(1.0, 0.25)));

            let light_dir = DVec3::new(25.0, 50.0, -25.0) - ray.at(attrib.t);
            let light = attrib.n.dot(light_dir.normalize()).max(0.0);
            let shade = SHADE * (1.0 - light);
            let n = attrib.n.as_ivec3();
            let sample = Sample {
                surface: Surface::Block(tex_idx, n, blk.pos().dot(n)),
                glyph,
                color: (color * (light * 0.8 + 0.5) + shade).min(DVec3::splat(255.0)),
                fill: tone * (light * 0.3 + 0.2) + shade * 0.6,
            };

            Some(sample.haze(attrib.t * ray.dir().length()))
        } else {
            result
        }
    }

    fn resolve(&self, cam: &Camera, x: usize, y: usize, center: Option<Sample>, sky: Cell) -> Cell {
        let samples =
            SUBSAMPLES.map(|(dx, dy)| self.trace(cam.ray_at(x as f64 + dx, y as f64 + dy)));
        let hits = samples.iter().flatten().count();
        if hits == 0 {
            return sky;
        }

        let count = |surface: Surface| {
            samples
                .iter()
                .flatten()
                .filter(|s| s.surface == surface)
                .count()
        };
        let front = samples
            .iter()
            .flatten()
            .chain(center.iter())
            .max_by_key(|s| count(s.surface))
            .unwrap();
        let size = count(front.surface);
        let mean = |value: fn(&Sample) -> DVec3| {
            let group = samples.iter().flatten();
            group
                .filter(|s| s.surface == front.surface)
                .map(value)
                .sum::<DVec3>()
                / size as f64
        };
        let color = mean(|s| s.color);
        let fill = mean(|s| s.fill);
        if hits == SUBSAMPLES.len() {
            let crease = if size < hits { CREASE } else { 1.0 };
            return Cell {
                glyph: front.glyph,
                color: color * crease,
                fill: fill * crease,
            };
        }

        let mut mask = 0;
        let mut full = false;
        for quadrant in 0..4 {
            let first = quadrant / 2 * 4 + quadrant % 2;
            let hits = [first, first + 2].map(|i| samples[i].is_some());
            if hits.contains(&true) {
                mask |= 1 << quadrant;
            }
            full |= hits == [true; 2];
        }
        let solid = fill.lerp(color, 0.35);
        Cell {
            glyph: QUADRANTS[mask],
            color: if full {
                solid
            } else {
                sky.fill.lerp(solid, 0.5)
            },
            fill: sky.fill,
        }
    }
}

pub fn render_scene(
    fb: &mut Framebuffer,
    scene: &Scene,
    textures: &[Texture],
    cam: &Camera,
    player_names: &HashMap<usize, String>,
) {
    let tracer = Tracer {
        scene,
        textures,
        highlight: game::raycast(
            Ray::new(cam.orig(), cam.dir()),
            scene,
            (0.01, INTERACTION_DIST),
        ),
        steps: [
            cam.ray_at(1.0, 0.0).dir() - cam.ray_at(0.0, 0.0).dir(),
            cam.ray_at(0.0, 1.0).dir() - cam.ray_at(0.0, 0.0).dir(),
        ],
    };
    let (width, height) = (fb.width(), fb.height());

    let mut centers = vec![None; width * height];
    parallel_rows(&mut centers, width, |y, row| {
        for (x, center) in row.iter_mut().enumerate() {
            *center = tracer.trace(cam.ray(x, y));
        }
    });

    let surface = |x: usize, y: usize| centers[y * width + x].map(|s: Sample| s.surface);
    let backdrop = &*fb;
    let mut cells = vec![None; width * height];
    parallel_rows(&mut cells, width, |y, row| {
        for (x, cell) in row.iter_mut().enumerate() {
            let center = centers[y * width + x];
            let own = surface(x, y);
            let edge = (x > 0 && surface(x - 1, y) != own)
                || (x + 1 < width && surface(x + 1, y) != own)
                || (y > 0 && surface(x, y - 1) != own)
                || (y + 1 < height && surface(x, y + 1) != own);
            *cell = match backdrop.cell(x, y) {
                Some(sky) if edge => Some(tracer.resolve(cam, x, y, center, sky)),
                _ => center.map(|s| Cell {
                    glyph: s.glyph,
                    color: s.color,
                    fill: s.fill,
                }),
            };
        }
    });

    for (i, cell) in cells.into_iter().enumerate() {
        if let Some(cell) = cell {
            let (x, y) = (i % width, i / width);
            fb.write(x, y, cell.glyph, sky::to_color(cell.color));
            fb.write_bg(x, y, sky::to_color(cell.fill));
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
