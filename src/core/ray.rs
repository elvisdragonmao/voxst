use glam::DVec3;

#[derive(Copy, Clone)]
pub struct Ray {
    orig: DVec3,
    dir: DVec3,
}

impl Ray {
    pub fn new(orig: DVec3, dir: DVec3) -> Self {
        Self { orig, dir }
    }

    pub fn orig(&self) -> DVec3 {
        self.orig
    }
    pub fn dir(&self) -> DVec3 {
        self.dir
    }

    pub fn at(&self, t: f64) -> DVec3 {
        self.orig + t * self.dir
    }
}
