use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Color, Print, SetBackgroundColor, SetForegroundColor},
    terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate},
};
use glam::DVec3;
use std::io::{self, Write};

use super::Cell;

#[derive(Copy, Clone)]
struct Pixel {
    glyph: char,
    fg_color: Color,
    bg_color: Color,
}

fn blend(base: Color, over: Color, opacity: f32) -> Color {
    let (
        Color::Rgb { r, g, b },
        Color::Rgb {
            r: r2,
            g: g2,
            b: b2,
        },
    ) = (base, over)
    else {
        return over;
    };
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * opacity).round() as u8;
    Color::Rgb {
        r: mix(r, r2),
        g: mix(g, g2),
        b: mix(b, b2),
    }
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

    pub(super) fn cell(&self, x: usize, y: usize) -> Option<Cell> {
        let pixel = self.pixels[y * self.width + x];
        let rgb = |color| match color {
            Color::Rgb { r, g, b } => Some(DVec3::new(r as f64, g as f64, b as f64)),
            _ => None,
        };
        Some(Cell {
            glyph: pixel.glyph,
            color: rgb(pixel.fg_color)?,
            fill: rgb(pixel.bg_color)?,
        })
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

    pub fn shade(&mut self, x: usize, y: usize, w: usize, h: usize, color: Color, opacity: f32) {
        for row in y..(y + h).min(self.height) {
            for col in x..(x + w).min(self.width) {
                let pixel = &mut self.pixels[row * self.width + col];
                pixel.fg_color = blend(pixel.fg_color, color, opacity);
                pixel.bg_color = blend(pixel.bg_color, color, opacity);
            }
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
            for (to, from) in self.pixels[dest..dest + n]
                .iter_mut()
                .zip(&source.pixels[start..start + n])
            {
                if from.glyph != ' ' {
                    to.glyph = from.glyph;
                    to.fg_color = from.fg_color;
                    if from.bg_color != Color::Reset {
                        to.bg_color = from.bg_color;
                    }
                }
            }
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
