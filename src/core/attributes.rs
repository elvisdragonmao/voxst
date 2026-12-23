use glam::{DVec2, DVec3};

#[derive(Copy, Clone)]
pub struct Attributes {
    pub t: f64,
    pub n: DVec3,
    pub uv: DVec2,
}
