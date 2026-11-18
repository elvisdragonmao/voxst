use crate::render::Texture;
use std::{error::Error, fs};

pub struct TextureLoader {
    textures: Vec<Texture>,
}

impl TextureLoader {
    pub fn new() -> Self {
        Self {
            textures: Vec::new(),
        }
    }

    pub fn load(&mut self, prefix: &str) -> Result<(), Box<dyn Error>> {
        let mut tex_paths: Vec<_> = fs::read_dir(prefix)?
            .filter_map(|res| res.ok())
            .map(|entry| entry.path())
            .collect();

        tex_paths.sort();

        self.textures = tex_paths
            .into_iter()
            .map(|path| Texture::load(path).unwrap())
            .collect();
        Ok(())
    }

    pub fn textures(&self) -> &[Texture] {
        &self.textures
    }
}

impl Default for TextureLoader {
    fn default() -> Self {
        Self::new()
    }
}
