use image::ImageReader;
use std::collections::HashMap;
use std::error::Error;
use std::{env, fs};

const ALPHABET: [u8; 8] = *b"#%&*@$0=";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    let image = ImageReader::open(&args[1])?.decode()?.into_rgb8();

    let mut colors = HashMap::new();
    let mut buf = Vec::new();
    for y in 0..image.height() {
        for x in 0..image.width() {
            let color = image.get_pixel(x, y).0;
            let alphabet = ALPHABET[colors.len() % ALPHABET.len()];
            let glyph = colors.entry(color).or_insert(alphabet);

            let [r, g, b] = color;
            buf.push(*glyph);
            buf.push(r);
            buf.push(g);
            buf.push(b);
        }
    }

    fs::write(&args[2], &buf)?;
    Ok(())
}
