pub mod aabb;
pub mod chunk;
pub mod colors;
pub mod columns;
pub mod generator;
pub mod level;
pub mod light;
pub mod loader;
pub mod position;
pub mod region;
pub mod shapes;
pub mod storage;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

use crate::data::blocks::BlockState;
use crate::game::block_entity::BlockEntity;
use crate::version::rules;
use chunk::Chunk;
use loader::ChunkLoader;
use position::{BlockPos, ChunkPos, Vec3};

#[derive(Default)]
pub struct QuickHasher(u64);

impl Hasher for QuickHasher {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|byte| self.write_u32(*byte as u32));
    }

    fn write_u32(&mut self, value: u32) {
        self.0 = (self.0.rotate_left(5) ^ value as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_i32(&mut self, value: i32) {
        self.write_u32(value as u32);
    }

    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
}

pub type QuickMap<K, V> = HashMap<K, V, BuildHasherDefault<QuickHasher>>;
pub type QuickSet<K> = HashSet<K, BuildHasherDefault<QuickHasher>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Dimension {
    Overworld,
    Nether,
    End,
}

impl Dimension {
    pub const ALL: [Dimension; 3] = [Dimension::Overworld, Dimension::Nether, Dimension::End];

    pub fn id(self) -> i32 {
        match self {
            Dimension::Overworld => 0,
            Dimension::Nether => -1,
            Dimension::End => 1,
        }
    }

    pub fn from_id(id: i32) -> Dimension {
        match id {
            -1 => Dimension::Nether,
            1 => Dimension::End,
            _ => Dimension::Overworld,
        }
    }

    pub fn has_sky(self) -> bool {
        self == Dimension::Overworld
    }

    pub fn folder(self) -> &'static str {
        match self {
            Dimension::Overworld => "",
            Dimension::Nether => "DIM-1",
            Dimension::End => "DIM1",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ScheduledTick {
    time: i64,
    order: u64,
    pos: BlockPos,
    block: u16,
}

pub struct World {
    pub dimension: Dimension,
    pub loader: ChunkLoader,
    chunks: QuickMap<ChunkPos, Chunk>,
    requested: QuickSet<ChunkPos>,
    changes: Vec<BlockPos>,
    ticks: BTreeSet<ScheduledTick>,
    waiting: QuickSet<(BlockPos, u16)>,
    tick_order: u64,
    pub age: i64,
}

impl World {
    pub fn new(dimension: Dimension, loader: ChunkLoader, age: i64) -> Self {
        World {
            dimension,
            loader,
            chunks: QuickMap::default(),
            requested: QuickSet::default(),
            changes: Vec::new(),
            ticks: BTreeSet::new(),
            waiting: QuickSet::default(),
            tick_order: 0,
            age,
        }
    }

    pub fn has_sky(&self) -> bool {
        self.dimension.has_sky()
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    pub fn chunk_mut(&mut self, pos: ChunkPos) -> Option<&mut Chunk> {
        self.chunks.get_mut(&pos)
    }

    pub fn live_in(&mut self, pos: ChunkPos) {
        const WORTH_SAVING: i64 = 6000;

        if let Some(chunk) = self.chunk_mut(pos) {
            chunk.inhabited += 1;
            chunk.dirty |= chunk.inhabited % WORTH_SAVING == 0;
        }
    }

    pub fn chunk_positions(&self) -> Vec<ChunkPos> {
        self.chunks.keys().copied().collect()
    }

    pub fn chunks_mut(&mut self) -> impl Iterator<Item = &mut Chunk> {
        self.chunks.values_mut()
    }

    pub fn loaded_chunks(&self) -> usize {
        self.chunks.len()
    }

    pub fn is_loaded(&self, pos: BlockPos) -> bool {
        self.chunks.contains_key(&pos.chunk())
    }

    pub fn is_ready(&self, pos: ChunkPos) -> bool {
        pos.around(1).all(|near| self.chunks.contains_key(&near))
    }

    pub fn request(&mut self, pos: ChunkPos) {
        if self.chunks.contains_key(&pos) || !self.requested.insert(pos) {
            return;
        }

        self.loader.load(pos);
    }

    pub fn insert(&mut self, chunk: Chunk) {
        let pos = chunk.pos;
        self.requested.remove(&pos);
        self.chunks.insert(pos, chunk);
        self.join_light(pos);
    }

    pub fn remove(&mut self, pos: ChunkPos) -> Option<Chunk> {
        let gone: Vec<ScheduledTick> = self.ticks.iter().filter(|tick| tick.pos.chunk() == pos).copied().collect();
        for tick in gone {
            self.ticks.remove(&tick);
            self.waiting.remove(&(tick.pos, tick.block));
        }

        self.chunks.remove(&pos)
    }

    pub fn block(&self, pos: BlockPos) -> BlockState {
        let chunk = self.chunks.get(&pos.chunk());

        chunk.map_or(BlockState::AIR, |chunk| chunk.block(pos.x as usize & 15, pos.y, pos.z as usize & 15))
    }

    pub fn set_block(&mut self, pos: BlockPos, state: BlockState) -> bool {
        let Some(chunk) = self.chunks.get_mut(&pos.chunk()) else {
            return false;
        };

        let (x, z) = (pos.x as usize & 15, pos.z as usize & 15);
        let old = chunk.block(x, pos.y, z);
        if !(0..rules().build_height).contains(&pos.y) || old == state {
            return false;
        }

        chunk.set_block(x, pos.y, z, state);
        self.changes.push(pos);
        if old.opacity() != state.opacity() || old.light() != state.light() {
            self.update_light(pos);
        }

        true
    }

    pub fn take_changes(&mut self) -> Vec<BlockPos> {
        std::mem::take(&mut self.changes)
    }

    pub fn resend(&mut self, pos: BlockPos) {
        self.changes.push(pos);
    }

    pub fn block_entity(&self, pos: BlockPos) -> Option<&BlockEntity> {
        self.chunks.get(&pos.chunk())?.block_entities.get(&pos)
    }

    pub fn block_entity_mut(&mut self, pos: BlockPos) -> Option<&mut BlockEntity> {
        let chunk = self.chunks.get_mut(&pos.chunk())?;
        chunk.dirty = true;

        chunk.block_entities.get_mut(&pos)
    }

    pub fn set_block_entity(&mut self, pos: BlockPos, entity: BlockEntity) {
        if let Some(chunk) = self.chunks.get_mut(&pos.chunk()) {
            chunk.dirty = true;
            chunk.block_entities.insert(pos, entity);
        }
    }

    pub fn remove_block_entity(&mut self, pos: BlockPos) -> Option<BlockEntity> {
        self.chunks.get_mut(&pos.chunk())?.block_entities.remove(&pos)
    }

    pub fn schedule(&mut self, pos: BlockPos, block: u16, delay: i64) {
        if !self.waiting.insert((pos, block)) {
            return;
        }

        self.tick_order += 1;
        self.ticks.insert(ScheduledTick {
            time: self.age + delay,
            order: self.tick_order,
            pos,
            block,
        });
    }

    pub fn due_ticks(&mut self, limit: usize) -> Vec<(BlockPos, u16)> {
        let due = self.ticks.iter().take_while(|tick| tick.time <= self.age).take(limit);
        let due: Vec<ScheduledTick> = due.copied().collect();
        for tick in &due {
            self.ticks.remove(tick);
            self.waiting.remove(&(tick.pos, tick.block));
        }

        due.into_iter().map(|tick| (tick.pos, tick.block)).collect()
    }

    pub fn ticks_in(&self, pos: ChunkPos) -> Vec<(BlockPos, u16, i64)> {
        let inside = self.ticks.iter().filter(|tick| tick.pos.chunk() == pos);

        inside.map(|tick| (tick.pos, tick.block, tick.time - self.age)).collect()
    }

    pub fn height(&self, x: i32, z: i32) -> i32 {
        let chunk = self.chunks.get(&ChunkPos::new(x >> 4, z >> 4));

        chunk.map_or(0, |chunk| chunk.height(x as usize & 15, z as usize & 15))
    }

    pub fn sees_sky(&self, pos: BlockPos) -> bool {
        self.has_sky() && pos.y >= self.height(pos.x, pos.z)
    }

    pub fn rain_height(&self, x: i32, z: i32) -> i32 {
        let ground = self.height(x, z);
        let stops_rain = |y: &i32| {
            let state = self.block(BlockPos::new(x, *y, z));
            state.is_solid() || state.is_liquid()
        };

        (ground..256).rev().find(stops_rain).map_or(ground, |top| top + 1)
    }

    pub fn biome(&self, x: i32, z: i32) -> u8 {
        let chunk = self.chunks.get(&ChunkPos::new(x >> 4, z >> 4));

        chunk.map_or(1, |chunk| chunk.biomes[(z as usize & 15) << 4 | x as usize & 15])
    }

    pub fn light_at(&self, pos: BlockPos, sky_darkness: u8) -> u8 {
        let Some(chunk) = self.chunks.get(&pos.chunk()) else {
            return 0;
        };

        let (x, z) = (pos.x as usize & 15, pos.z as usize & 15);
        let sky = chunk.sky_light(x, pos.y, z).saturating_sub(sky_darkness);

        sky.max(chunk.block_light(x, pos.y, z))
    }

    pub fn sky_light_at(&self, pos: BlockPos) -> u8 {
        let chunk = self.chunks.get(&pos.chunk());

        chunk.map_or(0, |chunk| chunk.sky_light(pos.x as usize & 15, pos.y, pos.z as usize & 15))
    }

    pub fn block_at(&self, spot: Vec3) -> BlockState {
        self.block(BlockPos::containing(spot))
    }
}
