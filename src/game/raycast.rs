use crate::core::{Attributes, Ray};
use super::{Block, Scene};

pub fn raycast(ray: Ray, scene: &Scene, far: f64) -> Option<(Block, Attributes)> {
    let mut range = (0.0, far);
    let mut nearest_attrib = None;
    for blk in scene.blocks() {
        if let Some(attrib) = blk.aabb().intersect(ray, range) {
            range.1 = attrib.t;
            nearest_attrib = Some((blk, attrib));
        }
    }
    nearest_attrib
}
