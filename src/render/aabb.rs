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

    pub fn min(&self) -> DVec3 {
        self.a.min(self.b)
    }

    pub fn max(&self) -> DVec3 {
        self.a.max(self.b)
    }

    pub fn union(&self, rhs: &Aabb) -> Aabb {
        Aabb {
            a: self.a.min(self.b.min(rhs.a.min(rhs.b))),
            b: self.a.max(self.b.max(rhs.a.max(rhs.b))),
        }
    }

    pub fn intersect(&self, ray: Ray, mut range: (f64, f64)) -> Option<Attributes> {
        let min_p = self.min();
        let max_p = self.max();
        let mut hit_axis = None;
        let mut hit_sign = 0.0;

        for i in 0..3 {
            let dir = ray.dir()[i];
            let orig = ray.orig()[i];

            if dir.abs() < 1e-12 {
                if orig < min_p[i] || orig > max_p[i] {
                    return None;
                }
                continue;
            }

            let invdir = 1.0 / dir;
            let mut t_near = (min_p[i] - orig) * invdir;
            let mut t_far = (max_p[i] - orig) * invdir;
            let mut sign = -1.0;

            if t_near > t_far {
                std::mem::swap(&mut t_near, &mut t_far);
                sign = 1.0;
            }

            if t_near > range.0 {
                range.0 = t_near;
                hit_axis = Some(i);
                hit_sign = sign;
            }
            if t_far < range.1 {
                range.1 = t_far;
            }

            if range.1 <= range.0 {
                return None;
            }
        }

        let t = range.0;
        let p = ray.at(t);
        let size = max_p - min_p;
        let uvx = ((p.x - min_p.x) / size.x).clamp(0.0, 1.0);
        let uvy = ((p.y - min_p.y) / size.y).clamp(0.0, 1.0);
        let uvz = ((p.z - min_p.z) / size.z).clamp(0.0, 1.0);

        let (axis, sign) = if let Some(axis) = hit_axis {
            (axis, hit_sign)
        } else {
            let dir = p - (min_p + max_p) / 2.0;
            let ax = dir.x.abs();
            let ay = dir.y.abs();
            let az = dir.z.abs();
            if ax >= ay && ax >= az {
                (0, if dir.x >= 0.0 { 1.0 } else { -1.0 })
            } else if ay >= ax && ay >= az {
                (1, if dir.y >= 0.0 { 1.0 } else { -1.0 })
            } else {
                (2, if dir.z >= 0.0 { 1.0 } else { -1.0 })
            }
        };

        match (axis, sign > 0.0) {
            (0, true) => Some(Attributes {
                t,
                n: DVec3::new(1.0, 0.0, 0.0),
                uv: DVec2::new(1.0 - uvz, uvy),
            }),
            (0, false) => Some(Attributes {
                t,
                n: DVec3::new(-1.0, 0.0, 0.0),
                uv: DVec2::new(uvz, uvy),
            }),
            (1, true) => Some(Attributes {
                t,
                n: DVec3::new(0.0, 1.0, 0.0),
                uv: DVec2::new(uvx, 1.0 - uvz),
            }),
            (1, false) => Some(Attributes {
                t,
                n: DVec3::new(0.0, -1.0, 0.0),
                uv: DVec2::new(uvx, uvz),
            }),
            (_, true) => Some(Attributes {
                t,
                n: DVec3::new(0.0, 0.0, 1.0),
                uv: DVec2::new(uvx, uvy),
            }),
            (_, false) => Some(Attributes {
                t,
                n: DVec3::new(0.0, 0.0, -1.0),
                uv: DVec2::new(1.0 - uvx, uvy),
            }),
        }
    }
}
