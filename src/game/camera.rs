use crate::core::Ray;
use glam::DVec3;

pub fn aspect_ratio(columns: usize, rows: usize, pixels: Option<(u16, u16)>) -> f64 {
    if let Some((w, h)) = pixels
        && w > 0
        && h > 0
    {
        return f64::from(w) / f64::from(h);
    }
    columns as f64 * 10.0 / (rows.max(1) as f64 * 22.0)
}

pub struct Camera {
    pub pos: DVec3,
    pub yaw: f64,
    pub pitch: f64,
    pub width: usize,
    pub height: usize,
    pub aspect_ratio: f64,
}

impl Camera {
    pub fn dir(&self) -> DVec3 {
        DVec3::new(0.0, 0.0, -1.0)
            .rotate_x(self.pitch.to_radians())
            .rotate_y(self.yaw.to_radians())
    }

    pub fn orig(&self) -> DVec3 {
        self.pos + DVec3::splat(0.5)
    }

    pub fn ray(&self, x: usize, y: usize) -> Ray {
        self.ray_at(x as f64, y as f64)
    }

    pub fn ray_at(&self, x: f64, y: f64) -> Ray {
        let aspect_ratio = self.aspect_ratio;

        let focal_len = 1.0;
        let viewport_height = 2.0;
        let viewport_width = aspect_ratio * viewport_height;

        let viewport_u = DVec3::new(viewport_width, 0.0, 0.0);
        let viewport_v = DVec3::new(0.0, -viewport_height, 0.0);

        let pix_du = viewport_u / self.width as f64;
        let pix_dv = viewport_v / self.height as f64;
        let pix_orig = DVec3::new(0.0, 0.0, -focal_len) - viewport_u / 2.0 - viewport_v / 2.0;

        let ray_dir = pix_orig + x * pix_du + y * pix_dv;
        let ray_dir = ray_dir.rotate_x(self.pitch.to_radians());
        let ray_dir = ray_dir.rotate_y(self.yaw.to_radians());

        Ray::new(self.orig(), ray_dir)
    }

    pub fn project(&self, world_pos: DVec3) -> Option<(usize, usize)> {
        let rel = world_pos - self.orig();
        let local = rel
            .rotate_y(-self.yaw.to_radians())
            .rotate_x(-self.pitch.to_radians());

        let depth = -local.z;
        if depth <= 0.1 {
            return None;
        }

        let aspect_ratio = self.aspect_ratio;

        let focal_len = 1.0;
        let viewport_height = 2.0;
        let viewport_width = aspect_ratio * viewport_height;

        let u = (local.x * focal_len / depth) / viewport_width + 0.5;
        let v = 0.5 - (local.y * focal_len / depth) / viewport_height;

        let sx = (u * self.width as f64).round() as isize;
        let sy = (v * self.height as f64).round() as isize;

        if sx >= 0 && sx < self.width as isize && sy >= 0 && sy < self.height as isize {
            Some((sx as usize, sy as usize))
        } else {
            None
        }
    }
}

#[test]
fn projection_uses_pixels_or_falls_back_to_character_cells() {
    assert_eq!(aspect_ratio(80, 24, Some((960, 480))), 2.0);
    assert_eq!(aspect_ratio(80, 24, Some((0, 0))), 800.0 / 528.0);
}
