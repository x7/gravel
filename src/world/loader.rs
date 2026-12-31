use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use crossbeam_channel::{Receiver, Sender, unbounded};

use super::chunk::{Chunk, UNKNOWN_BIOME};
use super::generator::Generator;
use super::light::light_chunk;
use super::position::{BlockPos, ChunkPos};
use super::storage::{SavedTick, Storage};
use crate::data::blocks::{self, BlockState};

pub struct Loaded {
    pub chunk: Chunk,
    pub ticks: Vec<SavedTick>,
    pub fresh: bool,
}

struct Save {
    chunk: Chunk,
    ticks: Vec<(BlockPos, u16, i64)>,
    age: i64,
}

enum Job {
    Load(ChunkPos),
    Save(ChunkPos),
}

struct Shared {
    storage: Storage,
    generator: Generator,
    has_sky: bool,
    unsaved: Mutex<HashMap<ChunkPos, Arc<Save>>>,
    saved: Condvar,
    finished: Sender<Loaded>,
}

pub struct ChunkLoader {
    jobs: Sender<Job>,
    finished: Receiver<Loaded>,
    shared: Arc<Shared>,
}

impl ChunkLoader {
    pub fn start(storage: Storage, generator: Generator, has_sky: bool, threads: usize) -> Self {
        let (jobs, queue) = unbounded::<Job>();
        let (sender, finished) = unbounded();
        let shared = Arc::new(Shared {
            storage,
            generator,
            has_sky,
            unsaved: Mutex::default(),
            saved: Condvar::new(),
            finished: sender,
        });
        for idx in 0..threads {
            let (queue, shared) = (queue.clone(), shared.clone());
            let worker = move || queue.iter().for_each(|job| shared.run(job));
            thread::Builder::new().name(format!("chunks-{idx}")).spawn(worker).unwrap();
        }

        ChunkLoader { jobs, finished, shared }
    }

    pub fn load(&self, pos: ChunkPos) {
        let _ = self.jobs.send(Job::Load(pos));
    }

    pub fn save(&self, chunk: Chunk, ticks: Vec<(BlockPos, u16, i64)>, age: i64) {
        let pos = chunk.pos;
        self.shared.unsaved.lock().unwrap().insert(pos, Arc::new(Save { chunk, ticks, age }));
        let _ = self.jobs.send(Job::Save(pos));
    }

    pub fn finished(&self) -> Option<Loaded> {
        self.finished.try_recv().ok()
    }

    pub fn wait_finished(&self) -> Loaded {
        self.finished.recv().expect("the chunk threads are gone")
    }

    pub fn wait_for_saves(&self) {
        let unsaved = self.shared.unsaved.lock().unwrap();
        drop(self.shared.saved.wait_while(unsaved, |unsaved| !unsaved.is_empty()).unwrap());
    }

    pub fn generate(&self, pos: ChunkPos) -> Chunk {
        self.shared.generate(pos)
    }

    pub fn warmth(&self, biome: u8, pos: BlockPos) -> f32 {
        self.shared.generator.warmth(biome, pos)
    }

    pub fn spawn_height(&self) -> Option<BlockPos> {
        self.shared.generator.find_spawn()
    }
}

impl Shared {
    fn run(&self, job: Job) {
        match job {
            Job::Load(pos) => {
                let _ = self.finished.send(self.load(pos));
            }
            Job::Save(pos) => self.save(pos),
        }
    }

    fn save(&self, pos: ChunkPos) {
        let Some(save) = self.unsaved.lock().unwrap().get(&pos).cloned() else {
            return;
        };

        if let Err(error) = self.storage.save(&save.chunk, &save.ticks, save.age) {
            crate::log::error(&format!("Could not save chunk {}, {}: {error}", pos.x, pos.z));
        }

        let mut unsaved = self.unsaved.lock().unwrap();
        if unsaved.get(&pos).is_some_and(|latest| Arc::ptr_eq(latest, &save)) {
            unsaved.remove(&pos);
        }

        self.saved.notify_all();
    }

    fn load(&self, pos: ChunkPos) -> Loaded {
        let unsaved = self.unsaved.lock().unwrap().get(&pos).cloned();
        if let Some(save) = unsaved {
            let ticks = save.ticks.iter().map(|(pos, block, delay)| SavedTick {
                pos: *pos,
                block: *block,
                delay: *delay,
            });
            return Loaded {
                chunk: save.chunk.clone(),
                ticks: ticks.collect(),
                fresh: false,
            };
        }

        match self.storage.load(pos, self.has_sky) {
            Ok(Some((mut chunk, ticks))) => {
                self.name_biomes(&mut chunk);
                return Loaded {
                    chunk,
                    ticks,
                    fresh: false,
                };
            }
            Ok(None) => {}
            Err(error) => {
                crate::log::error(&format!("Chunk {}, {} is broken, making a new one: {error}", pos.x, pos.z));
                self.storage.back_up(pos);
            }
        }

        let chunk = self.generate(pos);
        let ticks = flowing_ticks(&chunk);

        Loaded {
            chunk,
            ticks,
            fresh: true,
        }
    }

    fn name_biomes(&self, chunk: &mut Chunk) {
        if !chunk.biomes.contains(&UNKNOWN_BIOME) {
            return;
        }

        let made = self.generator.biomes(chunk.pos);
        let unknown = chunk.biomes.iter_mut().zip(made).filter(|(biome, _)| **biome == UNKNOWN_BIOME);
        unknown.for_each(|(biome, made)| *biome = made);
    }

    fn generate(&self, pos: ChunkPos) -> Chunk {
        let mut chunk = self.generator.generate(pos);
        light_chunk(&mut chunk);
        chunk.dirty = true;

        chunk
    }
}

fn flowing_ticks(chunk: &Chunk) -> Vec<SavedTick> {
    let mut ret = Vec::new();
    for (index, section) in chunk.sections.iter().enumerate().filter_map(|(index, part)| Some((index, part.as_ref()?)))
    {
        let flows = |state: &BlockState| matches!(state.id(), blocks::FLOWING_WATER | blocks::FLOWING_LAVA);
        let found = section.blocks.iter().enumerate().filter(|(_, state)| flows(state));
        ret.extend(found.map(|(cell, state)| SavedTick {
            pos: BlockPos::new(
                chunk.pos.x * 16 + (cell & 15) as i32,
                (index * 16 + (cell >> 8)) as i32,
                chunk.pos.z * 16 + (cell >> 4 & 15) as i32,
            ),
            block: state.id(),
            delay: 1,
        }));
    }

    ret
}
