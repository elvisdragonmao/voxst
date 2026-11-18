use crate::render::Aabb;
use glam::{DVec3, IVec3};

pub const NUM_BLOCKS: usize = 4;
const TEX_MAPS: [[usize; 6]; NUM_BLOCKS] = [
    [0, 0, 0, 0, 0, 0],
    [1, 1, 0, 2, 1, 1],
    [3, 3, 4, 4, 3, 3],
    [5, 5, 5, 5, 5, 5],
];

#[derive(Copy, Clone)]
pub struct Block {
    idx: usize,
    pos: IVec3,
}

impl Block {
    pub fn new(idx: usize, pos: IVec3) -> Self {
        Self { idx, pos }
    }

    pub fn idx(&self) -> usize {
        self.idx
    }

    pub fn pos(&self) -> IVec3 {
        self.pos
    }

    pub fn aabb(&self) -> Aabb {
        let (x, y, z) = (self.pos.x as f64, self.pos.y as f64, self.pos.z as f64);
        let a = DVec3::new(x - 0.5, y - 0.5, z - 0.5);
        let b = DVec3::new(x + 0.5, y + 0.5, z + 0.5);
        Aabb::new(a, b)
    }

    pub fn tex_idx(&self, n: DVec3) -> usize {
        if n.x < 0.0 {
            TEX_MAPS[self.idx][0]
        } else if n.x > 0.0 {
            TEX_MAPS[self.idx][1]
        } else if n.y < 0.0 {
            TEX_MAPS[self.idx][2]
        } else if n.y > 0.0 {
            TEX_MAPS[self.idx][3]
        } else if n.z < 0.0 {
            TEX_MAPS[self.idx][4]
        } else {
            TEX_MAPS[self.idx][5]
        }
    }
}
