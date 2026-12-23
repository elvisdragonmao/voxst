use super::{Block, Scene};
use crate::core::{Attributes, Ray};
use glam::{DVec3, IVec3};

pub fn raycast(ray: Ray, scene: &Scene, range: (f64, f64)) -> Option<(Block, Attributes)> {
    let aabb = scene.aabb();
    let start = aabb.intersect(ray, range)?.t;
    let min_p = aabb.min().as_ivec3();
    let max_p = aabb.max().as_ivec3();

    let mut pos = ray.at(start).floor().as_ivec3();
    let mut step = IVec3::ZERO;
    let mut t_next = DVec3::INFINITY;
    let mut t_delta = DVec3::INFINITY;
    for i in 0..3 {
        let dir = ray.dir()[i];
        if dir.abs() < 1e-12 {
            continue;
        }
        step[i] = if dir > 0.0 { 1 } else { -1 };
        t_next[i] = ((pos[i] + step[i].max(0)) as f64 - ray.orig()[i]) / dir;
        t_delta[i] = 1.0 / dir.abs();
    }

    loop {
        if let Some(blk) = scene.get(pos)
            && let Some(attrib) = blk.aabb().intersect(ray, range)
        {
            return Some((blk, attrib));
        }

        let axis = if t_next.x <= t_next.y && t_next.x <= t_next.z {
            0
        } else if t_next.y <= t_next.z {
            1
        } else {
            2
        };
        if t_next[axis] > range.1 || step[axis] == 0 {
            return None;
        }
        pos[axis] += step[axis];
        t_next[axis] += t_delta[axis];
        if (step[axis] > 0 && pos[axis] >= max_p[axis])
            || (step[axis] < 0 && pos[axis] < min_p[axis])
        {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{game::Camera, server::populate, world::TERRAINS};

    fn scan(ray: Ray, scene: &Scene, mut range: (f64, f64)) -> Option<(Block, Attributes)> {
        let mut nearest = None;
        for blk in scene.blocks() {
            if let Some(attrib) = blk.aabb().intersect(ray, range) {
                range.1 = attrib.t;
                nearest = Some((blk, attrib));
            }
        }
        nearest
    }

    fn camera(pos: DVec3, yaw: f64, pitch: f64, width: usize, height: usize) -> Camera {
        Camera {
            pos,
            yaw,
            pitch,
            width,
            height,
            aspect_ratio: 1.5,
        }
    }

    fn compare(terrain: &str, script: &str) {
        let mut scene = Scene::new();
        populate(script, &mut scene).unwrap();
        for pos in [
            DVec3::new(0., 3., 5.),
            DVec3::new(7.31, 13.7, -8.43),
            DVec3::new(-40.2, 6.1, 30.9),
        ] {
            for (yaw, pitch) in [(0., 0.), (37., -20.), (143., 15.), (251., -89.)] {
                let cam = camera(pos, yaw, pitch, 24, 12);
                for far in [5.0, f64::INFINITY] {
                    for (x, y) in (0..24).flat_map(|x| (0..12).map(move |y| (x, y))) {
                        let ray = cam.ray(x, y);
                        let hit = raycast(ray, &scene, (0.01, far)).map(|h| h.1.t);
                        let expected = scan(ray, &scene, (0.01, far)).map(|h| h.1.t);
                        assert!(
                            match (hit, expected) {
                                (Some(a), Some(b)) => (a - b).abs() < 1e-9,
                                (a, b) => a.is_none() && b.is_none(),
                            },
                            "{terrain} {pos} {yaw} {pitch} {x},{y}: {hit:?} {expected:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn traversal_matches_full_scan() {
        std::thread::scope(|s| {
            for &(terrain, script) in TERRAINS {
                s.spawn(move || compare(terrain, script));
            }
        });
    }
}
