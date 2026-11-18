use crate::Ray;
use glam::{DVec3, IVec3};

pub mod block;
pub mod camera;
pub mod raycast;
pub mod scene;
pub mod texture_loader;

pub use block::{Block, NUM_BLOCKS};
pub use camera::Camera;
pub use raycast::raycast;
pub use scene::Scene;
pub use texture_loader::TextureLoader;

pub const INTERACTION_DIST: f64 = 5.0;

fn place_block(scene: &mut Scene, cam: &Camera, blk_idx: usize) {
    let attrib = raycast(Ray::new(cam.pos, cam.dir()), scene, INTERACTION_DIST);
    if let Some((blk, attrib)) = attrib {
        let n = IVec3::new(attrib.n.x as i32, attrib.n.y as i32, attrib.n.z as i32);
        scene.try_insert(Block::new(blk_idx, blk.pos() + n));
    }
}

fn destroy_block(scene: &mut Scene, cam: &Camera) {
    let attrib = raycast(Ray::new(cam.pos, cam.dir()), scene, INTERACTION_DIST);
    if let Some((blk, _)) = attrib {
        scene.remove(blk.pos());
    }
}

fn player_move(scene: &Scene, pos: &mut DVec3, diff: DVec3) {
    let blk_pos = (*pos + diff + DVec3::new(0.5, 0.5, 0.5)).floor();
    let blk_pos = IVec3::new(blk_pos.x as i32, blk_pos.y as i32, blk_pos.z as i32);
    if !scene.exists(blk_pos) {
        *pos += diff;
    } else {
        let blk_pos = (*pos + DVec3::new(0.5, 0.5, 0.5)).floor();
        let blk_pos = IVec3::new(blk_pos.x as i32, blk_pos.y as i32, blk_pos.z as i32);
        if scene.exists(blk_pos) {
            *pos += diff;
        }
    }
}

pub fn handle_input(c: u8, scene: &mut Scene, cam: &mut Camera, delta: f64, blk_idx: &mut usize) {
    let move_speed = 10.0;
    let rotate_speed = 90.0;

    let move_dir = DVec3::new(cam.dir().x, 0.0, cam.dir().z).normalize();
    let move_right = move_dir.cross(DVec3::new(0.0, 1.0, 0.0)).normalize();

    match c {
        // movement
        b'w' => player_move(scene, &mut cam.pos, move_dir * delta * move_speed),
        b'a' => player_move(
            scene,
            &mut cam.pos,
            -move_right * delta * move_speed,
        ),
        b's' => player_move(scene, &mut cam.pos, -move_dir * delta * move_speed),
        b'd' => player_move(
            scene,
            &mut cam.pos,
            move_right * delta * move_speed,
        ),
        // camera direction
        b'h' => cam.yaw += delta * rotate_speed,
        b'j' => cam.pitch -= delta * rotate_speed,
        b'k' => cam.pitch += delta * rotate_speed,
        b'l' => cam.yaw -= delta * rotate_speed,
        // ascend/descend
        b' ' => player_move(
            scene,
            &mut cam.pos,
            DVec3::new(0.0, delta * move_speed, 0.0),
        ),
        b'\'' => player_move(
            scene,
            &mut cam.pos,
            DVec3::new(0.0, -delta * move_speed, 0.0),
        ),
        // create/destroy blocks
        b'=' => *blk_idx = (*blk_idx + 1) % NUM_BLOCKS,
        b'-' => {
            *blk_idx = if *blk_idx == 0 {
                NUM_BLOCKS - 1
            } else {
                *blk_idx - 1
            }
        }
        b'c' => place_block(scene, cam, *blk_idx),
        b'x' => destroy_block(scene, cam),
        // wildcard
        _ => (),
    }
}
