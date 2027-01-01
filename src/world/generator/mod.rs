pub mod biome;
pub mod canvas;
mod caves;
mod climatic;
mod decorator;
mod end;
mod features;
mod land;
mod layered;
mod layers;
mod nether;
mod noise;
mod overworld;
#[cfg(test)]
mod reference;
mod shores;
mod stages;
pub mod structures;
mod surface;
mod trees;

pub use biome::climate;
pub use structures::nearest_stronghold;
pub use trees::{Ground, TreeKind, grow};

use super::Dimension;
use super::chunk::{BIOMES, Chunk};
use super::position::{BlockPos, ChunkPos};
use crate::data::blocks::{self, BlockState};
use end::EndIsland;
use nether::Nether;
use overworld::Overworld;
use stages::Terrain;

pub enum Generator {
    Overworld(Box<Overworld>),
    Nether(Box<Nether>),
    End(Box<EndIsland>),
    Flat,
    Void,
}

impl Generator {
    pub fn new(kind: &str, dimension: Dimension, seed: i64, structures: bool) -> Self {
        match (dimension, kind) {
            (Dimension::Nether, _) => Generator::Nether(Box::new(Nether::new(seed, structures))),
            (Dimension::End, _) => Generator::End(Box::new(EndIsland::new(seed, structures))),
            (_, "flat") => Generator::Flat,
            (_, "void") => Generator::Void,
            _ => Generator::Overworld(Box::new(Overworld::new(seed, structures))),
        }
    }

    pub fn generate(&self, pos: ChunkPos) -> Chunk {
        match self {
            Generator::Overworld(generator) => generator.generate(pos),
            Generator::Nether(generator) => generator.generate(pos),
            Generator::End(generator) => generator.generate(pos),
            Generator::Flat => flat(pos),
            Generator::Void => void(pos),
        }
    }

    pub fn biomes(&self, pos: ChunkPos) -> [u8; BIOMES] {
        match self {
            Generator::Overworld(generator) => generator.biomes(pos),
            Generator::Nether(_) => [biome::HELL; BIOMES],
            Generator::End(_) => [biome::END; BIOMES],
            _ => [biome::PLAINS; BIOMES],
        }
    }

    pub fn warmth(&self, biome: u8, pos: BlockPos) -> f32 {
        match self {
            Generator::Overworld(generator) => generator.warmth(biome, pos),
            _ => biome::climate(biome).0,
        }
    }

    pub fn find_spawn(&self) -> Option<BlockPos> {
        match self {
            Generator::Overworld(generator) => Some(generator.find_spawn()),
            Generator::Flat => Some(BlockPos::new(0, 4, 0)),
            Generator::Void => Some(BlockPos::new(0, 65, 0)),
            _ => None,
        }
    }
}

fn fill_layer(chunk: &mut Chunk, y: i32, block: u16) {
    for idx in 0..256 {
        chunk.set_block(idx & 15, y, idx >> 4, BlockState::new(block, 0));
    }
}

fn flat(pos: ChunkPos) -> Chunk {
    let mut chunk = Chunk::empty(pos, true);
    for (y, block) in [blocks::BEDROCK, blocks::DIRT, blocks::DIRT, blocks::GRASS].into_iter().enumerate() {
        fill_layer(&mut chunk, y as i32, block);
    }

    chunk
}

fn void(pos: ChunkPos) -> Chunk {
    let mut chunk = Chunk::empty(pos, true);
    if pos == ChunkPos::new(0, 0) || pos == ChunkPos::new(-1, 0) {
        fill_layer(&mut chunk, 64, blocks::STONE);
    }

    chunk
}
