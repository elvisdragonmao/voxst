use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Color, Print, SetBackgroundColor, SetForegroundColor},
    terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate},
};
use std::io::{self, Write};

#[derive(Copy, Clone)]
struct Pixel {
    glyph: char,
    fg_color: Color,
    bg_color: Color,
}

#[derive(Clone)]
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

    pub fn text(&mut self, mut x: usize, y: usize, text: &str, color: Color) {
        if y >= self.height {
            return;
        }
        for c in text.chars() {
            let n = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
            if n == 0 {
                continue;
            }
            if x + n > self.width {
                break;
            }
            self.write(x, y, c, color);
            if n == 2 {
                self.write(x + 1, y, '\0', color);
            }
            x += n;
        }
    }

    pub fn stripe(&mut self, x: usize, y: usize, n: usize, bg: Color) {
        if y >= self.height {
            return;
        }
        for i in x..(x + n).min(self.width) {
            self.write_bg(i, y, bg);
            self.write(i, y, ' ', Color::Reset);
        }
    }

    pub fn blit(&mut self, source: &Self, x: usize, y: usize) {
        let n = source.width.min(self.width.saturating_sub(x));
        if n == 0 {
            return;
        }
        for row in 0..source.height.min(self.height.saturating_sub(y)) {
            let dest = (y + row) * self.width + x;
            let start = row * source.width;
            self.pixels[dest..dest + n].copy_from_slice(&source.pixels[start..start + n]);
        }
    }

    pub fn present(&self, stdout: &mut impl Write) -> io::Result<()> {
        let mut buf = Vec::with_capacity(self.pixels.len() * 8);
        queue!(buf, BeginSynchronizedUpdate)?;
        let (mut fg, mut bg) = (None, None);
        for (y, line) in self.pixels.chunks_exact(self.width).enumerate() {
            queue!(buf, MoveTo(0, y as u16))?;
            for pixel in line {
                if pixel.glyph == '\0' {
                    continue;
                }
                if bg != Some(pixel.bg_color) {
                    queue!(buf, SetBackgroundColor(pixel.bg_color))?;
                    bg = Some(pixel.bg_color);
                }
                if pixel.glyph != ' ' && fg != Some(pixel.fg_color) {
                    queue!(buf, SetForegroundColor(pixel.fg_color))?;
                    fg = Some(pixel.fg_color);
                }
                queue!(buf, Print(pixel.glyph))?;
            }
        }
        queue!(buf, EndSynchronizedUpdate)?;
        stdout.write_all(&buf)?;
        stdout.flush()
    }
}
