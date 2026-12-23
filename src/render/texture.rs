use glam::{DVec2, DVec3};
use std::{fs, io, path::Path};

pub struct Texture {
    width: usize,
    height: usize,
    texels: Vec<(char, (u8, u8, u8))>,
    tones: Vec<DVec3>,
}

impl Texture {
    pub fn load<P: AsRef<Path>>(path: P) -> io::Result<Texture> {
        let bytes = fs::read(path)?;
        Ok(Self::decode(&bytes))
    }

    pub fn decode(bytes: &[u8]) -> Self {
        let width = 16;
        let height = 16;
        let mut texels = Vec::new();

        for texel in bytes.as_chunks::<4>().0 {
            let glyph = texel[0] as char;
            let r = texel[1];
            let g = texel[2];
            let b = texel[3];
            texels.push((glyph, (r, g, b)));
        }

        let tones = texels
            .chunks(width)
            .map(|row| {
                let sum: DVec3 = row
                    .iter()
                    .map(|&(_, (r, g, b))| DVec3::new(r as f64, g as f64, b as f64))
                    .sum();
                sum / row.len() as f64
            })
            .collect();

        Self {
            width,
            height,
            texels,
            tones,
        }
    }

    pub fn read(&self, x: usize, y: usize) -> (char, (u8, u8, u8)) {
        self.texels[y * self.width + x]
    }

    pub fn sample(&self, uv: DVec2) -> (char, (u8, u8, u8)) {
        let x = (uv.x * (self.width - 1) as f64).round() as usize;
        self.read(x, self.row(uv))
    }

    pub fn tone(&self, uv: DVec2) -> DVec3 {
        self.tones[self.row(uv)]
    }

    fn row(&self, uv: DVec2) -> usize {
        ((1.0 - uv.y) * (self.height - 1) as f64).round() as usize
    }
}
