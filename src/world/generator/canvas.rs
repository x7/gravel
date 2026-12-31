use std::collections::HashMap;
use std::sync::Arc;

use super::structures::{Plan, put};
use super::trees::Ground;
use crate::data::blocks::{self, BlockState};
use crate::version::rules;
use crate::world::chunk::Chunk;
use crate::world::position::{BlockPos, ChunkPos};

pub struct Canvas {
    pub corner: BlockPos,
    pub plan: Plan,
    origin: ChunkPos,
    side: i32,
    chunks: Vec<Chunk>,
    touched: Vec<BlockPos>,
}

#[derive(Default)]
pub struct Patch {
    changes: HashMap<ChunkPos, Vec<(BlockPos, BlockState)>>,
    plan: Plan,
}

pub fn tiles(origin: ChunkPos) -> [ChunkPos; 4] {
    [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(dx, dz)| ChunkPos::new(origin.x + dx, origin.z + dz))
}

impl Canvas {
    pub fn new(origin: ChunkPos, side: i32, ground: impl Fn(ChunkPos) -> Arc<Chunk>) -> Self {
        let places = (0..side * side).map(|idx| ChunkPos::new(origin.x + idx / side, origin.z + idx % side));

        Canvas {
            corner: BlockPos::new(origin.x * 16, 0, origin.z * 16),
            plan: Plan::default(),
            origin,
            side,
            chunks: places.map(|pos| ground(pos).as_ref().clone()).collect(),
            touched: Vec::new(),
        }
    }

    fn slot(&self, pos: BlockPos) -> Option<usize> {
        let (dx, dz) = ((pos.x >> 4) - self.origin.x, (pos.z >> 4) - self.origin.z);
        let inside = (0..self.side).contains(&dx) && (0..self.side).contains(&dz);

        inside.then_some((dx * self.side + dz) as usize)
    }

    pub fn height(&self, x: i32, z: i32) -> i32 {
        let slot = self.slot(BlockPos::new(x, 0, z));

        slot.map_or(0, |slot| self.chunks[slot].height(x as usize & 15, z as usize & 15))
    }

    pub fn on_ground(&self, x: i32, z: i32) -> BlockPos {
        BlockPos::new(x, self.height(x, z), z)
    }

    pub fn on_floor(&self, x: i32, z: i32) -> BlockPos {
        let firm = |y: &i32| {
            let state = self.block(BlockPos::new(x, *y, z));
            is_firm(state) && !state.is_leaves()
        };

        BlockPos::new(x, (0..256).rev().find(firm).unwrap_or(-1) + 1, z)
    }

    pub fn biome(&self, x: i32, z: i32) -> u8 {
        let slot = self.slot(BlockPos::new(x, 0, z)).unwrap_or(0);

        self.chunks[slot].biomes[(z as usize & 15) << 4 | x as usize & 15]
    }

    pub fn sky_light(&self, pos: BlockPos) -> i32 {
        let step = rules().ground.shade_deepens as i32;
        let above = (pos.y..self.height(pos.x, pos.z)).rev();
        let shades = above.map(|y| self.block(BlockPos::new(pos.x, y, pos.z)).opacity() as i32);

        shades.fold(15, |light, shade| light - shade.max((light < 15) as i32 * step)).max(0)
    }

    #[cfg(test)]
    pub fn into_chunks(mut self) -> Vec<Chunk> {
        self.chunks.iter_mut().for_each(|chunk| self.plan.draw(chunk));

        self.chunks
    }

    pub fn settle(&mut self) {
        let mut loose: Vec<BlockPos> = self.touched.clone();
        loose.retain(|pos| matches!(self.block(*pos).id(), blocks::SAND | blocks::GRAVEL));
        loose.sort_by_key(|pos| (pos.y, pos.x, pos.z));
        loose.dedup();
        for pos in loose {
            let gives = |state: BlockState| state.is_air() || state.is_liquid() || state.id() == blocks::FIRE;
            let drop = (1..pos.y).take_while(|down| gives(self.block(pos.offset(0, -down, 0)))).count() as i32;
            let state = self.block(pos);
            if drop > 0 {
                self.set(pos, BlockState::AIR);
                self.set(pos.offset(0, -drop, 0), state);
            }
        }
    }

    pub fn finish(mut self) -> Patch {
        self.settle();
        let mut touched = std::mem::take(&mut self.touched);
        touched.sort();
        touched.dedup();
        let mut changes: HashMap<ChunkPos, Vec<(BlockPos, BlockState)>> = HashMap::new();
        for pos in touched {
            changes.entry(pos.chunk()).or_default().push((pos, self.block(pos)));
        }

        Patch {
            changes,
            plan: self.plan,
        }
    }
}

impl Ground for Canvas {
    fn block(&self, pos: BlockPos) -> BlockState {
        let chunk = self.slot(pos).map(|slot| &self.chunks[slot]);

        chunk.map_or(BlockState::AIR, |chunk| chunk.block(pos.x as usize & 15, pos.y, pos.z as usize & 15))
    }

    fn set(&mut self, pos: BlockPos, state: BlockState) {
        if let Some(slot) = self.slot(pos).filter(|_| (0..256).contains(&pos.y)) {
            self.chunks[slot].set_block(pos.x as usize & 15, pos.y, pos.z as usize & 15, state);
            self.touched.push(pos);
        }
    }
}

pub fn is_firm(state: BlockState) -> bool {
    state.blocks_movement() && !matches!(state.id(), blocks::WATERLILY | blocks::SNOW_LAYER | blocks::CARPET)
}

fn is_vein(state: BlockState) -> bool {
    let ore = matches!(state.id(), blocks::STONE | blocks::DIRT | blocks::GRAVEL | blocks::MONSTER_EGG);

    ore || matches!(
        state.id(),
        14..=16 | blocks::LAPIS_ORE | blocks::DIAMOND_ORE | blocks::REDSTONE_ORE | blocks::EMERALD_ORE
    )
}

impl Patch {
    pub fn overlay(&self, chunk: &mut Chunk) {
        for (pos, state) in self.changes.get(&chunk.pos).into_iter().flatten() {
            put(chunk, *pos, *state);
        }

        self.plan.draw(chunk);
    }

    pub fn apply(&self, before: &Chunk, chunk: &mut Chunk) {
        for (pos, state) in self.changes.get(&chunk.pos).into_iter().flatten() {
            let (x, z) = (pos.x as usize & 15, pos.z as usize & 15);
            let (old, current) = (before.block(x, pos.y, z), chunk.block(x, pos.y, z));
            let wins = match old.id() {
                blocks::STONE => !is_vein(*state),
                _ => state.is_cube() && !state.is_leaves(),
            };
            if wins || current.id() == old.id() {
                chunk.set_block(x, pos.y, z, *state);
            }
        }

        self.plan.draw(chunk);
    }
}
