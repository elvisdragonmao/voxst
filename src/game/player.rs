use crate::render::Aabb;
use glam::{DVec3, IVec3};

pub struct Player {
    id: usize,
    pos: DVec3,
}

impl Player {
    pub fn new(id: usize, pos: IVec3) -> Self {
        let pos = pos.as_dvec3() / 1000.0;
        Player { id, pos }
    }

    pub fn id(&self) -> usize {
        self.id
    }

    pub fn aabb(&self) -> Aabb {
        Aabb::new(self.pos, self.pos + DVec3::ONE)
    }
}
