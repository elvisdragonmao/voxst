use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Color, Print, SetBackgroundColor, SetForegroundColor},
};
use std::io::{self, Write};

#[derive(Copy, Clone)]
struct Pixel {
    glyph: char,
    fg_color: Color,
    bg_color: Color,
}

pub struct Framebuffer {
    width: usize,
    height: usize,
    pixels: Vec<Pixel>,
}

impl Framebuffer {
    pub fn new(width: usize, height: usize) -> Self {
        let default_pixel = Pixel {
            glyph: ' ',
            fg_color: Color::Reset,
            bg_color: Color::Reset,
        };
        let pixels = vec![default_pixel; width * height];
        Self {
            width,
            height,
            pixels,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn fill(&mut self, glyph: char, color: Color) {
        for pixel in &mut self.pixels {
            pixel.glyph = glyph;
            pixel.fg_color = color;
        }
    }

    pub fn clear(&mut self) {
        self.fill(' ', Color::Reset);
    }

    pub fn write(&mut self, x: usize, y: usize, glyph: char, color: Color) {
        let idx = y * self.width + x;
        self.pixels[idx].glyph = glyph;
        self.pixels[idx].fg_color = color;
    }

    pub fn write_bg(&mut self, x: usize, y: usize, color: Color) {
        let idx = y * self.width + x;
        self.pixels[idx].bg_color = color;
    }

    pub fn present(&self, stdout: &mut impl Write) -> io::Result<()> {
        queue!(stdout, MoveTo(0, 0))?;

        for (y, line) in self.pixels.chunks_exact(self.width).enumerate() {
            for pixel in line {
                queue!(
                    stdout,
                    SetBackgroundColor(pixel.bg_color),
                    SetForegroundColor(pixel.fg_color),
                    Print(pixel.glyph)
                )?;
            }

            if y < self.height - 1 {
                queue!(stdout, Print("\r\n"))?;
            }
        }

        stdout.flush()?;
        Ok(())
    }
}
