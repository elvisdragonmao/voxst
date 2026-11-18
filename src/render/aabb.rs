use crate::core::{Attributes, Ray};
use glam::{DVec2, DVec3};

#[derive(Clone)]
pub struct Aabb {
    a: DVec3,
    b: DVec3,
}

impl Aabb {
    pub fn new(a: DVec3, b: DVec3) -> Self {
        Self { a, b }
    }

    pub fn union(&self, rhs: &Aabb) -> Aabb {
        Aabb {
            a: self.a.min(self.b.min(rhs.a.min(rhs.b))),
            b: self.a.max(self.b.max(rhs.a.max(rhs.b))),
        }
    }

    pub(crate) fn interval(&self, ray: Ray, mut range: (f64, f64)) -> Option<(f64, f64)> {
        for axis in 0..3 {
            let direction = ray.dir()[axis];
            let origin = ray.orig()[axis];
            if direction.abs() < 1e-12 {
                if origin < self.a[axis] || origin > self.b[axis] {
                    return None;
                }
                continue;
            }
            let a = (self.a[axis] - origin) / direction;
            let b = (self.b[axis] - origin) / direction;
            range.0 = range.0.max(a.min(b));
            range.1 = range.1.min(a.max(b));
            if range.1 <= range.0 {
                return None;
            }
        }
        Some(range)
    }

    pub fn intersect(&self, ray: Ray, mut range: (f64, f64)) -> Option<Attributes> {
        for i in 0..3 {
            let invdir = 1.0 / ray.dir()[i];
            let t0 = (self.a[i] - ray.orig()[i]) * invdir;
            let t1 = (self.b[i] - ray.orig()[i]) * invdir;

            if t0 < t1 {
                if t0 > range.0 {
                    range.0 = t0;
                }
                if t1 < range.1 {
                    range.1 = t1;
                }
            } else {
                if t1 > range.0 {
                    range.0 = t1;
                }
                if t0 < range.1 {
                    range.1 = t0;
                }
            }

            if range.1 <= range.0 {
                return None;
            }
        }

        let t = range.0;
        let p = ray.at(t);
        let uvx = (p.x - self.a.x) / (self.b.x - self.a.x);
        let uvy = (p.y - self.a.y) / (self.b.y - self.a.y);
        let uvz = (p.z - self.a.z) / (self.b.z - self.a.z);

        let dir = p - (self.a + self.b) / 2.0;
        if dir.x.abs() > dir.y.abs() && dir.x.abs() > dir.z.abs() {
            if dir.x > 0.0 {
                Some(Attributes {
                    t,
                    n: DVec3::new(1.0, 0.0, 0.0),
                    uv: DVec2::new(1.0 - uvz, uvy),
                })
            } else {
                Some(Attributes {
                    t,
                    n: DVec3::new(-1.0, 0.0, 0.0),
                    uv: DVec2::new(uvz, uvy),
                })
            }
        } else if dir.y.abs() > dir.x.abs() && dir.y.abs() > dir.z.abs() {
            if dir.y > 0.0 {
                Some(Attributes {
                    t,
                    n: DVec3::new(0.0, 1.0, 0.0),
                    uv: DVec2::new(uvx, 1.0 - uvz),
                })
            } else {
                Some(Attributes {
                    t,
                    n: DVec3::new(0.0, -1.0, 0.0),
                    uv: DVec2::new(uvx, uvz),
                })
            }
        } else {
            if dir.z > 0.0 {
                Some(Attributes {
                    t,
                    n: DVec3::new(0.0, 0.0, 1.0),
                    uv: DVec2::new(uvx, uvy),
                })
            } else {
                Some(Attributes {
                    t,
                    n: DVec3::new(0.0, 0.0, -1.0),
                    uv: DVec2::new(1.0 - uvx, uvy),
                })
            }
        }
    }
}
