use crate::core::Ray;
use glam::DVec3;

const FULL_BLOCK_WIDTH: usize = 10;
const FULL_BLOCK_HEIGHT: usize = 22;

pub struct Camera {
    pub pos: DVec3,
    pub yaw: f64,
    pub pitch: f64,
    pub width: usize,
    pub height: usize,
}

impl Camera {
    pub fn dir(&self) -> DVec3 {
        DVec3::new(0.0, 0.0, -1.0)
            .rotate_x(self.pitch.to_radians())
            .rotate_y(self.yaw.to_radians())
    }

    pub fn orig(&self) -> DVec3 {
        DVec3::new(self.pos.x, self.pos.y + 0.5, self.pos.z)
    }

    pub fn ray(&self, x: usize, y: usize) -> Ray {
        let aspect_ratio =
            (self.width * FULL_BLOCK_WIDTH) as f64 / (self.height * FULL_BLOCK_HEIGHT) as f64;

        let focal_len = 1.0;
        let viewport_height = 2.0;
        let viewport_width = aspect_ratio * viewport_height;

        let viewport_u = DVec3::new(viewport_width, 0.0, 0.0);
        let viewport_v = DVec3::new(0.0, -viewport_height, 0.0);

        let pix_du = viewport_u / self.width as f64;
        let pix_dv = viewport_v / self.height as f64;
        let pix_orig = DVec3::new(0.0, 0.0, -focal_len) - viewport_u / 2.0 - viewport_v / 2.0;

        let ray_dir = pix_orig + x as f64 * pix_du + y as f64 * pix_dv;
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

        let aspect_ratio =
            (self.width * FULL_BLOCK_WIDTH) as f64 / (self.height * FULL_BLOCK_HEIGHT) as f64;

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
