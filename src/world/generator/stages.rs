use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::canvas::{Canvas, Patch, tiles};
use super::structures::{Site, Structures};
use crate::data::blocks::{self, BlockState};
use crate::random::JavaRandom;
use crate::world::chunk::Chunk;
use crate::world::position::ChunkPos;

const CACHED: usize = 512;

type Cache<T> = Mutex<HashMap<ChunkPos, Arc<T>>>;

#[derive(Default)]
pub struct Stages {
    structures: Option<Structures>,
    bare: Cache<Chunk>,
    built: Cache<Chunk>,
    drawn: Cache<Drawn>,
    patches: Cache<Patch>,
}

pub struct Drawn {
    patch: Patch,
    random: JavaRandom,
    village: bool,
}

pub trait Terrain: Site + Sized {
    fn stages(&self) -> &Stages;
    fn shape(&self, pos: ChunkPos) -> Chunk;
    fn decorate(&self, canvas: &mut Canvas, random: &mut JavaRandom, village: bool);
    fn dice(&self, origin: ChunkPos) -> JavaRandom;

    fn bare(&self, pos: ChunkPos) -> Arc<Chunk> {
        remember(&self.stages().bare, pos, || self.shape(pos))
    }

    fn built(&self, pos: ChunkPos) -> Arc<Chunk> {
        remember(&self.stages().built, pos, || {
            let mut chunk = self.bare(pos).as_ref().clone();
            for origin in tiles(ChunkPos::new(pos.x - 1, pos.z - 1)) {
                self.drawn(origin).patch.overlay(&mut chunk);
            }

            join_rails(&mut chunk);

            chunk
        })
    }

    fn drawn(&self, origin: ChunkPos) -> Arc<Drawn> {
        remember(&self.stages().drawn, origin, || {
            let mut random = self.dice(origin);
            let mut canvas = Canvas::new(origin, 2, |pos| self.bare(pos));
            let structures = self.stages().structures.as_ref();
            let village = structures.is_some_and(|known| known.paint(&mut canvas, origin, self, &mut random));

            Drawn {
                patch: canvas.finish(),
                random,
                village,
            }
        })
    }

    #[cfg(test)]
    fn resume(&self, origin: ChunkPos) -> (JavaRandom, bool) {
        let drawn = self.drawn(origin);

        (drawn.random.clone(), drawn.village)
    }

    fn patch(&self, origin: ChunkPos) -> Arc<Patch> {
        remember(&self.stages().patches, origin, || {
            let mut canvas = Canvas::new(origin, 2, |pos| self.built(pos));
            let drawn = self.drawn(origin);
            self.decorate(&mut canvas, &mut drawn.random.clone(), drawn.village);
            canvas.finish()
        })
    }

    fn generate(&self, pos: ChunkPos) -> Chunk {
        let built = self.built(pos);
        let mut chunk = built.as_ref().clone();
        for origin in tiles(ChunkPos::new(pos.x - 1, pos.z - 1)) {
            self.patch(origin).apply(&built, &mut chunk);
        }

        chunk
    }
}

impl Stages {
    pub fn new(structures: Option<Structures>) -> Self {
        Stages {
            structures,
            ..Stages::default()
        }
    }
}

fn join_rails(chunk: &mut Chunk) {
    for (y, z) in (1..64).flat_map(|y| (0..16).map(move |z| (y, z))) {
        let pair = [chunk.block(7, y, z), chunk.block(8, y, z)];
        if pair.iter().all(|state| state.id() == blocks::RAIL) {
            let across = BlockState::new(blocks::RAIL, 1);
            [7, 8].into_iter().for_each(|x| chunk.set_block(x, y, z, across));
        }
    }
}

fn remember<T>(cache: &Cache<T>, pos: ChunkPos, make: impl FnOnce() -> T) -> Arc<T> {
    if let Some(known) = cache.lock().unwrap().get(&pos) {
        return known.clone();
    }

    let fresh = Arc::new(make());
    let mut cache = cache.lock().unwrap();
    if cache.len() >= CACHED {
        cache.clear();
    }

    cache.insert(pos, fresh.clone());

    fresh
}
