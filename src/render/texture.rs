use glam::{DVec2, DVec3};
use std::{fs, io, path::Path};

const SIZE: usize = 16;
const LEVELS: usize = 5;
const SHARPNESS: f64 = 0.75;

type Texel = (char, DVec3);

pub struct Texture {
    levels: Vec<Vec<Texel>>,
}

impl Texture {
    pub fn load<P: AsRef<Path>>(path: P) -> io::Result<Texture> {
        let bytes = fs::read(path)?;
        Ok(Self::decode(&bytes))
    }

    pub fn decode(bytes: &[u8]) -> Self {
        let texels: Vec<Texel> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[glyph, r, g, b]| (glyph as char, DVec3::new(r as f64, g as f64, b as f64)))
            .collect();

        let levels = (0..LEVELS * LEVELS)
            .map(|i| reduce(&texels, 1 << (i % LEVELS), 1 << (i / LEVELS)))
            .collect();

        Self { levels }
    }

    pub fn sample(&self, uv: DVec2, footprint: DVec2) -> Texel {
        let level = |size: f64| {
            let texels = (size * SIZE as f64).clamp(1.0, 2.0 * SIZE as f64);
            (texels.log2() - SHARPNESS).round().max(0.0) as usize
        };
        let (lx, ly) = (level(footprint.x), level(footprint.y));
        let (width, height) = (SIZE >> lx, SIZE >> ly);
        let x = ((uv.x * width as f64) as usize).min(width - 1);
        let y = (((1.0 - uv.y) * height as f64) as usize).min(height - 1);
        self.levels[ly * LEVELS + lx][y * width + x]
    }
}

fn reduce(texels: &[Texel], step_x: usize, step_y: usize) -> Vec<Texel> {
    let mut result = Vec::new();
    for y in (0..SIZE).step_by(step_y) {
        for x in (0..SIZE).step_by(step_x) {
            let area = || {
                (y..y + step_y)
                    .flat_map(move |j| (x..x + step_x).map(move |i| texels[j * SIZE + i]))
            };
            let mean = area().map(|(_, color)| color).sum::<DVec3>() / (step_x * step_y) as f64;
            let (glyph, _) = area()
                .min_by(|a, b| {
                    let dist = |t: &Texel| t.1.distance_squared(mean);
                    dist(a).total_cmp(&dist(b))
                })
                .unwrap();
            result.push((glyph, mean));
        }
    }
    result
}

#[test]
fn distant_texture_does_not_depend_on_the_sampled_point() {
    let texture = Texture::decode(include_bytes!("../../assets/textures/05_planks.bin"));
    let far = DVec2::splat(3.0);
    let expected = texture.sample(DVec2::ZERO, far);
    for i in 0..=20 {
        let uv = DVec2::new(i as f64 / 20.0, 1.0 - i as f64 / 20.0);
        assert_eq!(texture.sample(uv, far), expected);
    }
}
