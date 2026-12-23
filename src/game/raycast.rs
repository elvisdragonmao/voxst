use super::{Block, Scene};
use crate::core::{Attributes, Ray};

pub fn raycast(ray: Ray, scene: &Scene, mut range: (f64, f64)) -> Option<(Block, Attributes)> {
    let mut nearest_attrib = None;
    scene.aabb().intersect(ray, range)?;

    for blk in scene.blocks() {
        if let Some(attrib) = blk.aabb().intersect(ray, range) {
            range.1 = attrib.t;
            nearest_attrib = Some((blk, attrib));
        }
    }

    nearest_attrib
}
