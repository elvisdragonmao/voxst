use crate::render::Aabb;
use glam::{DVec3, IVec3};

pub struct Player {
    id: usize,
    pub color: usize,
    pos: DVec3,
}

impl Player {
    pub fn new(id: usize, pos: IVec3, color: usize) -> Self {
        let pos = pos.as_dvec3() / 1000.0;
        Player { id, pos, color }
    }

    pub fn id(&self) -> usize {
        self.id
    }

    pub fn aabb(&self) -> Aabb {
        Self::bounds(self.pos)
    }

    pub fn bounds(pos: DVec3) -> Aabb {
        Aabb::new(pos - DVec3::Y, pos + DVec3::ONE)
    }
}

#[test]
fn body_matches_head_and_feet_cells() {
    let player = Player::new(1, IVec3::new(0, 3000, 5000), 1);
    assert_eq!(player.aabb().min(), DVec3::new(0., 2., 5.));
    assert_eq!(player.aabb().max(), DVec3::new(1., 4., 6.));
}
