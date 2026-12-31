use std::collections::BTreeMap;

use bytes::Bytes;

use super::Game;
use super::player::Player;
use crate::version::wire;
use crate::world::chunk::Chunk;
use crate::world::loader::Loaded;
use crate::world::position::{BlockPos, ChunkPos};
use crate::world::{Dimension, QuickSet};
use crate::{fire, refused};

const SENT_PER_TICK: usize = 6;
const MAX_REQUESTS: usize = 64;
const MULTI_LIMIT: usize = 64;

fn spiral(center: ChunkPos, radius: i32) -> Vec<ChunkPos> {
    let mut ret: Vec<ChunkPos> = center.around(radius).collect();
    ret.sort_by_key(|pos| (pos.x - center.x).pow(2) + (pos.z - center.z).pow(2));

    ret
}

fn chunk_packets(chunk: &Chunk) -> impl Iterator<Item = Bytes> {
    let tagged = chunk.block_entities.iter().filter_map(|(pos, entity)| entity.packet(*pos));

    std::iter::once(wire().chunk(chunk)).chain(tagged)
}

pub const ISLAND: ChunkPos = ChunkPos { x: 0, z: 0 };
pub const ISLAND_RADIUS: i32 = 8;

impl Game {
    pub fn receive_chunks(&mut self) {
        for index in 0..self.worlds.len() {
            let dimension = self.worlds[index].dimension;
            while let Some(loaded) = self.worlds[index].loader.finished() {
                self.accept_chunk(dimension, loaded);
            }
        }
    }

    pub fn accept_chunk(&mut self, dimension: Dimension, loaded: Loaded) {
        let (pos, entities) = (loaded.chunk.pos, loaded.chunk.saved_entities.clone());
        let world = self.world_mut(dimension);
        world.insert(loaded.chunk);
        for tick in loaded.ticks {
            world.schedule(tick.pos, tick.block, tick.delay);
        }

        self.revive_entities(dimension, &entities);
        fire!(self, "chunk_load", dimension.id(), pos.x, pos.z, loaded.fresh);
    }

    pub fn stream_chunks(&mut self) {
        let ids: Vec<i32> = self.players.keys().copied().collect();
        for id in ids {
            self.update_view(id);
            self.send_chunks(id);
        }

        if self.tick % 40 == 0 {
            self.land_blocks(|_| true);
            self.unload_chunks(&self.wanted_chunks());
        }
    }

    fn wanted_chunks(&self) -> Vec<QuickSet<ChunkPos>> {
        let mut wanted: Vec<QuickSet<ChunkPos>> = self.worlds.iter().map(|_| QuickSet::default()).collect();
        for player in self.players.values() {
            let center = ChunkPos::containing(player.body.pos);
            wanted[player.body.dimension as usize].extend(center.around(player.view_distance + 2));
        }

        if self.config.world.generator != "void" {
            let spawn = self.level.spawn.unwrap_or_default().chunk();
            wanted[Dimension::Overworld as usize].extend(spawn.around(2));
        }

        if self.players.values().any(|player| player.body.dimension == Dimension::End) {
            wanted[Dimension::End as usize].extend(ISLAND.around(ISLAND_RADIUS));
        }

        wanted
    }

    fn update_view(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let center = ChunkPos::containing(player.body.pos);
        if player.center == Some(center) {
            return;
        }

        player.center = Some(center);
        let radius = player.view_distance;
        let left: Vec<ChunkPos> = player.chunks.iter().filter(|pos| pos.distance(center) > radius).copied().collect();
        for pos in left {
            player.chunks.remove(&pos);
            player.send(wire().unload_chunk(pos));
        }

        let missing = spiral(center, radius).into_iter().filter(|pos| !player.chunks.contains(pos));
        player.queue = missing.collect();
    }

    fn send_chunks(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let world = &mut self.worlds[player.body.dimension as usize];
        let mut sent = 0;
        let mut kept = std::collections::VecDeque::new();
        while let Some(pos) = player.queue.pop_front() {
            if sent >= SENT_PER_TICK || kept.len() > MAX_REQUESTS {
                kept.push_back(pos);
                break;
            }

            if !world.is_ready(pos) {
                pos.around(1).for_each(|near| world.request(near));
                kept.push_back(pos);
                continue;
            }

            player.outgoing.send(wire().room_for_chunk(pos));
            chunk_packets(world.chunk(pos).unwrap()).for_each(|packet| player.outgoing.send(packet));
            player.chunks.insert(pos);
            sent += 1;
        }

        kept.append(&mut player.queue);
        player.queue = kept;
    }

    fn unload_chunks(&mut self, wanted: &[QuickSet<ChunkPos>]) {
        for (index, wanted) in wanted.iter().enumerate() {
            let loaded = self.worlds[index].chunk_positions();
            for pos in loaded.into_iter().filter(|pos| !wanted.contains(pos)) {
                self.unload_chunk(index, pos);
            }
        }
    }

    pub fn unload_chunk(&mut self, index: usize, pos: ChunkPos) {
        if refused!(self, "chunk_unload", self.worlds[index].dimension.id(), pos.x, pos.z) {
            return;
        }

        let saved = self.collect_entities(index, pos, true);
        let world = &mut self.worlds[index];
        let (ticks, age) = (world.ticks_in(pos), world.age);
        let Some(mut chunk) = world.remove(pos) else {
            return;
        };

        let changed = chunk.dirty || !saved.is_empty() || !chunk.saved_entities.is_empty();
        chunk.saved_entities = saved;
        if changed {
            world.loader.save(chunk, ticks, age);
        }
    }

    pub fn save_chunks(&mut self) {
        self.land_blocks(|_| true);
        for index in 0..self.worlds.len() {
            for pos in self.worlds[index].chunk_positions() {
                let entities = self.collect_entities(index, pos, false);
                let world = &mut self.worlds[index];
                let (ticks, age) = (world.ticks_in(pos), world.age);
                let chunk = world.chunk_mut(pos).unwrap();
                if !chunk.dirty && entities == chunk.saved_entities {
                    continue;
                }

                chunk.dirty = false;
                chunk.saved_entities = entities;
                let copy = chunk.clone();
                world.loader.save(copy, ticks, age);
            }
        }
    }

    pub fn show_chunk(&self, dimension: Dimension, pos: ChunkPos) {
        let Some(chunk) = self.world(dimension).chunk(pos) else {
            return;
        };

        let viewers = |player: &&Player| player.body.dimension == dimension && player.chunks.contains(&pos);
        for packet in chunk_packets(chunk) {
            self.players.values().filter(viewers).for_each(|player| player.send(packet.clone()));
        }
    }

    pub fn send_block_changes(&mut self) {
        for index in 0..self.worlds.len() {
            let changes = self.worlds[index].take_changes();
            if changes.is_empty() {
                continue;
            }

            let mut by_chunk: BTreeMap<ChunkPos, Vec<BlockPos>> = BTreeMap::new();
            changes.into_iter().for_each(|pos| by_chunk.entry(pos.chunk()).or_default().push(pos));
            for (chunk, mut spots) in by_chunk {
                spots.sort();
                spots.dedup();
                self.send_chunk_changes(index, chunk, &spots);
            }
        }
    }

    fn send_chunk_changes(&self, index: usize, pos: ChunkPos, spots: &[BlockPos]) {
        let world = &self.worlds[index];
        let Some(chunk) = world.chunk(pos) else {
            return;
        };

        let packet = match spots {
            [spot] => wire().block_change(*spot, world.block(*spot)),
            _ if spots.len() > MULTI_LIMIT => wire().chunk(chunk),
            _ => {
                let changes: Vec<_> = spots.iter().map(|spot| (*spot, world.block(*spot))).collect();
                wire().multi_block_change(pos, &changes)
            }
        };
        let extras: Vec<_> = spots
            .iter()
            .filter_map(|spot| chunk.block_entities.get(spot).and_then(|entity| entity.packet(*spot)))
            .collect();
        let viewers = self
            .players
            .values()
            .filter(|player| player.body.dimension == world.dimension && player.chunks.contains(&pos));
        for viewer in viewers {
            viewer.send(packet.clone());
            extras.iter().for_each(|extra| viewer.send(extra.clone()));
        }
    }
}
