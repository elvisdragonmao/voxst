use super::{Block, Scene};
use crate::core::{Attributes, Ray};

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

/// Traverses integer voxel cells instead of scanning every block in a server map.
pub(crate) fn raycast_grid(ray: Ray, scene: &Scene, far: f64) -> Option<(Block, Attributes)> {
    use glam::{DVec2, DVec3, IVec3};

    let (mut distance, exit) = scene.aabb().interval(ray, (0.0, f64::INFINITY))?;
    if distance > far {
        return None;
    }
    let probe = ray.at(distance + 1e-9_f64.min((exit - distance) / 2.0));
    let mut cell = (probe + DVec3::splat(0.5)).floor().as_ivec3();
    let mut step = IVec3::ZERO;
    let mut next = DVec3::splat(f64::INFINITY);
    let mut increment = next;
    for axis in 0..3 {
        let direction = ray.dir()[axis];
        if direction.abs() >= 1e-12 {
            step[axis] = if direction > 0.0 { 1 } else { -1 };
            let boundary = f64::from(cell[axis]) + 0.5 * f64::from(step[axis]);
            next[axis] = (boundary - ray.orig()[axis]) / direction;
            increment[axis] = direction.abs().recip();
        }
    }

    let mut entry_face: Option<IVec3> = None;
    loop {
        if let Some(block) = scene.block_at(cell) {
            let Some(normal) = entry_face else {
                return block
                    .aabb()
                    .intersect(ray, (0.0, f64::INFINITY))
                    .map(|attrs| (block, attrs));
            };
            let p = ray.at(distance) - cell.as_dvec3() + DVec3::splat(0.5);
            let uv = match normal.to_array() {
                [1, 0, 0] => DVec2::new(1.0 - p.z, p.y),
                [-1, 0, 0] => DVec2::new(p.z, p.y),
                [0, 1, 0] => DVec2::new(p.x, 1.0 - p.z),
                [0, -1, 0] => DVec2::new(p.x, p.z),
                [0, 0, 1] => DVec2::new(p.x, p.y),
                _ => DVec2::new(1.0 - p.x, p.y),
            };
            return Some((
                block,
                Attributes {
                    t: distance,
                    n: normal.as_dvec3(),
                    uv: uv.clamp(DVec2::ZERO, DVec2::ONE),
                },
            ));
        }

        distance = next.min_element();
        if distance > far || distance >= exit {
            return None;
        }
        entry_face = None;
        for axis in 0..3 {
            if next[axis] - distance <= 1e-12 {
                cell[axis] += step[axis];
                next[axis] += increment[axis];
                if entry_face.is_none() {
                    let mut normal = IVec3::ZERO;
                    normal[axis] = -step[axis];
                    entry_face = Some(normal);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DVec3, IVec3};

    #[test]
    fn grid_raycast_selects_nearest_voxel_and_includes_five_blocks() {
        let mut world = Scene::empty();
        world.set(Block::new(2, IVec3::new(0, 3, -2)));
        world.set(Block::new(1, IVec3::new(0, 3, 0)));
        let ray = Ray::new(DVec3::new(0.0, 3.0, 5.5), DVec3::NEG_Z);
        let (block, hit) = raycast_grid(ray, &world, 5.0).unwrap();
        assert_eq!(block.pos(), IVec3::new(0, 3, 0));
        assert_eq!(hit.n, DVec3::Z);
        assert_eq!(hit.t, 5.0);
        assert!(raycast_grid(ray, &world, 4.99).is_none());
    }
}
