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
        Aabb::new(
            pos + DVec3::new(0.2, -1.0, 0.2),
            pos + DVec3::new(0.8, 0.8, 0.8),
        )
    }
}

#[test]
fn body_is_centered_and_stands_on_the_feet_cell() {
    let body = Player::new(1, IVec3::new(0, 3000, 5000), 1).aabb();
    assert!(body.min().abs_diff_eq(DVec3::new(0.2, 2.0, 5.2), 1e-9));
    assert!(body.max().abs_diff_eq(DVec3::new(0.8, 3.8, 5.8), 1e-9));
}
