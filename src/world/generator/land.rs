use super::canvas::Canvas;
use super::layers::Area;
use crate::random::JavaRandom;
use crate::world::chunk::{BIOMES, Chunk};
use crate::world::position::{BlockPos, ChunkPos};

pub type Frost<'a> = Box<dyn Fn(u8, BlockPos) -> bool + 'a>;

pub trait Land: Send + Sync {
    fn sea_level(&self) -> i32;
    fn biomes(&self, pos: ChunkPos) -> [u8; BIOMES];
    fn shapes(&self, pos: ChunkPos, lifts: &[f64]) -> Vec<(f64, f64)>;
    fn paint(&self, chunk: &mut Chunk, random: &mut JavaRandom);
    fn plant(&self, canvas: &mut Canvas, biome: u8, random: &mut JavaRandom);
    fn warmth(&self, biome: u8, pos: BlockPos) -> f32;
    fn frost(&self, corner: BlockPos) -> Frost<'_>;
    fn home(&self, random: &mut JavaRandom) -> (i32, i32);
    fn home_soil(&self) -> u16;

    fn biome(&self, x: i32, z: i32) -> u8 {
        self.biomes(ChunkPos::new(x >> 4, z >> 4))[((z & 15) << 4 | x & 15) as usize]
    }

    fn biomes_near(&self, x: i32, z: i32, _: i32) -> Vec<u8> {
        vec![self.biome(x, z)]
    }
}

pub fn square(x: i32, z: i32, side: i32) -> Area {
    Area {
        x,
        z,
        width: side,
        depth: side,
    }
}
