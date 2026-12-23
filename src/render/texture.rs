use glam::DVec2;
use std::{fs, io, path::Path};

pub struct Texture {
    width: usize,
    height: usize,
    texels: Vec<(char, (u8, u8, u8))>,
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

        Self {
            width,
            height,
            texels,
        }
    }

    pub fn read(&self, x: usize, y: usize) -> (char, (u8, u8, u8)) {
        self.texels[y * self.width + x]
    }

    pub fn sample(&self, uv: DVec2) -> (char, (u8, u8, u8)) {
        let x = (uv.x * (self.width - 1) as f64).round() as usize;
        let y = ((1.0 - uv.y) * (self.height - 1) as f64).round() as usize;
        self.read(x, y)
    }
}
