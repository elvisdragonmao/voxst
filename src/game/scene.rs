use super::{Block, Player};
use crate::render::Aabb;
use glam::{DVec3, IVec3};
use indexmap::IndexMap;

pub struct Scene {
    aabb: Aabb,
    blocks: IndexMap<IVec3, usize>,
    players: IndexMap<usize, Player>,
}

impl Scene {
    pub fn new() -> Self {
        let blocks = IndexMap::new();
        let players = IndexMap::new();

        /*
        blocks.insert(IVec3::new(0, 0, 0), 0);
        for x in -16..=16 {
            for z in -16..=16 {
                blocks.insert(IVec3::new(x, 0, z), 1);
            }
        }

        blocks.insert(IVec3::new(0, 1, 0), 2);
        blocks.insert(IVec3::new(0, 2, 0), 2);
        blocks.insert(IVec3::new(0, 3, 0), 2);
        blocks.insert(IVec3::new(0, 4, 0), 2);
        blocks.insert(IVec3::new(0, 5, 0), 2);

        blocks.insert(IVec3::new(-2, 1, -2), 3);
        blocks.insert(IVec3::new(-1, 1, -2), 3);
        blocks.insert(IVec3::new(0, 1, -2), 3);
        blocks.insert(IVec3::new(1, 1, -2), 3);
        blocks.insert(IVec3::new(2, 1, -2), 3);

        blocks.insert(IVec3::new(-2, 1, 2), 3);
        blocks.insert(IVec3::new(-1, 1, 2), 3);
        blocks.insert(IVec3::new(0, 1, 2), 3);
        blocks.insert(IVec3::new(1, 1, 2), 3);
        blocks.insert(IVec3::new(2, 1, 2), 3);

        blocks.insert(IVec3::new(-2, 1, -2), 3);
        blocks.insert(IVec3::new(-2, 1, -1), 3);
        blocks.insert(IVec3::new(-2, 1, 0), 3);
        blocks.insert(IVec3::new(-2, 1, 1), 3);
        blocks.insert(IVec3::new(-2, 1, 2), 3);

        blocks.insert(IVec3::new(2, 1, -2), 3);
        blocks.insert(IVec3::new(2, 1, -1), 3);
        blocks.insert(IVec3::new(2, 1, 0), 3);
        blocks.insert(IVec3::new(2, 1, 1), 3);
        blocks.insert(IVec3::new(2, 1, 2), 3);
        //for x in 0..5 {
        //    for y in 0..5 {
        //        for z in 0..5 {
        //            blocks.push(Block::new(3, IVec3::new(x + 5, y + 1, z)));
        //        }
        //    }
        //}
        */

        let aabb = Aabb::new(DVec3::ZERO, DVec3::ZERO);
        /*
        for (&pos, &idx) in &blocks {
            aabb = aabb.union(&Block::new(idx, pos).aabb());
        }
        */

        Self {
            aabb,
            blocks,
            players,
        }
    }

    pub fn aabb(&self) -> Aabb {
        self.aabb.clone()
    }

    pub fn blocks(&self) -> impl Iterator<Item = Block> {
        self.blocks.iter().map(|(&pos, &idx)| Block::new(idx, pos))
    }

    pub fn get(&self, pos: IVec3) -> Option<Block> {
        self.blocks.get(&pos).map(|&idx| Block::new(idx, pos))
    }

    pub fn exists(&self, pos: IVec3) -> bool {
        self.blocks.contains_key(&pos)
    }

    pub fn try_insert(&mut self, blk: Block) {
        self.blocks.entry(blk.pos()).or_insert(blk.idx());
        self.aabb = self.aabb.union(&blk.aabb());
    }

    pub fn remove(&mut self, pos: IVec3) {
        self.blocks.swap_remove(&pos);
    }

    pub fn players(&self) -> impl Iterator<Item = &Player> {
        self.players.iter().map(|(_, player)| player)
    }

    pub fn update_player(&mut self, idx: usize, player: Player) {
        self.players.insert(idx, player);
    }

    pub fn remove_player(&mut self, id: usize) {
        self.players.swap_remove(&id);
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}
