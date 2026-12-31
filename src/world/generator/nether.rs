use std::sync::Arc;

use std::f64::consts::PI;

use super::biome::HELL;
use super::canvas::Canvas;
use super::caves;
use super::features;
use super::noise::{Lattice, Perlin, mix, spread};
use super::stages::{Stages, Terrain};
use super::structures::{NETHER, Site, Structures};
use super::surface::SEA_LEVEL;
use super::trees::Ground;
use crate::data::blocks::{self, BlockState};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::chunk::Chunk;
use crate::world::position::{BlockPos, ChunkPos, FACES};

const LEVELS: usize = 17;
const LAVA_SEA: i32 = 32;
const ROCK: BlockState = BlockState::new(blocks::NETHERRACK, 0);
const LAVA: BlockState = BlockState::new(blocks::LAVA, 0);

pub struct Nether {
    seed: i64,
    low: Perlin,
    high: Perlin,
    blend: Perlin,
    patches: Perlin,
    thickness: Perlin,
    stages: Stages,
}

fn ceiling_shape() -> [f64; LEVELS] {
    std::array::from_fn(|level| {
        let wave = (level as f64 * PI * 6.0 / LEVELS as f64).cos() * 2.0;
        let edge = (4.0 - level.min(LEVELS - 1 - level) as f64).max(0.0);

        wave - edge * edge * edge * 10.0
    })
}

impl Site for Nether {
    fn ground(&self, pos: ChunkPos) -> Arc<Chunk> {
        self.bare(pos)
    }

    fn surface(&self, _: i32, _: i32) -> (i32, BlockState) {
        (64, ROCK)
    }

    fn biome(&self, _: i32, _: i32) -> u8 {
        HELL
    }

    fn biomes_near(&self, _: i32, _: i32, _: i32) -> Vec<u8> {
        vec![HELL]
    }
}

impl Nether {
    pub fn new(seed: i64, structures: bool) -> Self {
        let mut random = JavaRandom::new(seed);

        Nether {
            seed,
            low: Perlin::new(&mut random, 16),
            high: Perlin::new(&mut random, 16),
            blend: Perlin::new(&mut random, 8),
            patches: Perlin::new(&mut random, 4),
            thickness: Perlin::new(&mut random, 4),
            stages: Stages::new(structures.then(|| Structures::new(seed, NETHER))),
        }
    }

    fn density(&self, pos: ChunkPos) -> Vec<f64> {
        let (flat, tall) = (684.412, 2053.236);
        let lattice = |scale: [f64; 3]| Lattice {
            start: [pos.x * 4, 0, pos.z * 4],
            size: [5, LEVELS, 5],
            scale,
        };
        let blend = self.blend.sample(lattice([flat / 80.0, tall / 60.0, flat / 80.0]));
        let low = self.low.sample(lattice([flat, tall, flat]));
        let high = self.high.sample(lattice([flat, tall, flat]));
        let ceiling = ceiling_shape();
        let cells = (0..low.len()).map(|idx| {
            let level = idx % LEVELS;
            let amount = ((blend[idx] / 10.0 + 1.0) / 2.0).clamp(0.0, 1.0);
            let density = mix(amount, low[idx] / 512.0, high[idx] / 512.0) - ceiling[level];
            let roof = ((level as f64 - 13.0) / 3.0).max(0.0);
            density * (1.0 - roof) - 10.0 * roof
        });

        cells.collect()
    }

    fn paint(&self, chunk: &mut Chunk, random: &mut JavaRandom) {
        let (left, back) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let sheet = |scale: f64| Lattice {
            start: [left, back, 0],
            size: [16, 16, 1],
            scale: [scale; 3],
        };
        let sand = self.patches.sample(sheet(0.03125));
        let gravel = self.patches.sample(Lattice {
            start: [left, 109, back],
            size: [16, 1, 16],
            scale: [0.03125, 1.0, 0.03125],
        });
        let thickness = self.thickness.sample(sheet(0.0625));
        for spot in 0..256 {
            let (x, z) = (spot & 15, spot >> 4);
            let idx = x * 16 + z;
            let sandy = sand[idx] + random.double() * 0.2 > 0.0;
            let stony = gravel[idx] + random.double() * 0.2 > 0.0;
            let depth = (thickness[idx] / 3.0 + 3.0 + random.double() * 0.25) as i32;
            let shore = match (sandy, stony) {
                (true, _) => [BlockState::new(blocks::SOUL_SAND, 0); 2],
                (_, true) => [BlockState::new(blocks::GRAVEL, 0), ROCK],
                _ => [ROCK; 2],
            };
            paint_column(chunk, (x, z), depth, shore, random);
        }
    }
}

fn paint_column(
    chunk: &mut Chunk,
    (x, z): (usize, usize),
    thickness: i32,
    shore: [BlockState; 2],
    random: &mut JavaRandom,
) {
    let [mut top, mut filler] = [ROCK; 2];
    let mut depth = -1;
    for y in (0..128).rev() {
        if y >= 127 - random.below(5) || y <= random.below(5) {
            chunk.set_block(x, y, z, BlockState::new(blocks::BEDROCK, 0));
            continue;
        }

        let block = chunk.block(x, y, z);
        if block != ROCK || depth == 0 {
            depth = [depth, -1][block.is_air() as usize];
            continue;
        }

        if depth > 0 {
            depth -= 1;
            chunk.set_block(x, y, z, filler);
            continue;
        }

        if thickness <= 0 {
            [top, filler] = [BlockState::AIR, ROCK];
        }

        if thickness > 0 && (SEA_LEVEL - 3..=SEA_LEVEL + 2).contains(&y) {
            [top, filler] = shore;
        }

        if y <= SEA_LEVEL && top.is_air() {
            top = LAVA;
        }

        depth = thickness;
        chunk.set_block(x, y, z, [filler, top][(y >= SEA_LEVEL) as usize]);
    }
}

impl Terrain for Nether {
    fn stages(&self) -> &Stages {
        &self.stages
    }

    fn shape(&self, pos: ChunkPos) -> Chunk {
        let mut chunk = Chunk::empty(pos, false);
        chunk.biomes = [HELL; 256];
        spread(&self.density(pos), [4, 16, 4], [4, 8, 4], |[x, y, z], density| {
            let y = y as i32;
            if density > 0.0 {
                return chunk.set_block(x, y, z, ROCK);
            }

            if y < LAVA_SEA {
                chunk.set_block(x, y, z, LAVA);
            }
        });

        self.paint(&mut chunk, &mut JavaRandom::for_ground(pos.x, pos.z));
        caves::carve_nether(&mut chunk, self.seed);
        chunk.rebuild_heights();

        chunk
    }

    fn dice(&self, origin: ChunkPos) -> JavaRandom {
        let last = ChunkPos::new(origin.x + 1, origin.z + 1);
        let mut random = JavaRandom::for_ground(last.x, last.z);
        self.paint(&mut Chunk::empty(last, false), &mut random);

        random
    }

    fn decorate(&self, canvas: &mut Canvas, random: &mut JavaRandom, _: bool) {
        let corner = canvas.corner;
        let open = |random: &mut JavaRandom, low: i32, tall: i32| {
            let (dx, dy, dz) = (random.below(16) + 8, random.below(tall) + low, random.below(16) + 8);
            corner.offset(dx, dy, dz)
        };
        for _ in 0..8 {
            features::spring(canvas, open(random, 4, 120), blocks::FLOWING_LAVA, blocks::NETHERRACK);
        }

        let limit = random.below(10) + 1;
        for _ in 0..random.below(limit) + 1 {
            features::flames(canvas, open(random, 4, 120), random);
        }

        let limit = random.below(10) + 1;
        for _ in 0..random.below(limit) {
            hang_glowstone(canvas, open(random, 4, 120), random);
        }

        for _ in 0..10 {
            hang_glowstone(canvas, open(random, 0, 128), random);
        }

        for mushroom in [blocks::BROWN_MUSHROOM, blocks::RED_MUSHROOM] {
            if random.bool() {
                features::mushrooms(canvas, open(random, 0, 128), mushroom, random);
            }
        }

        if !rules().ground.nether_hides_treasure {
            return;
        }

        for _ in 0..16 {
            let start = open(random, 10, 108).offset(-8, 0, -8);
            features::vein(canvas, start, BlockState::new(blocks::QUARTZ_ORE, 0), 14, blocks::NETHERRACK, random);
        }

        for _ in 0..16 {
            let spot = open(random, 10, 108);
            let buried = FACES.iter().all(|face| canvas.block(spot.side(*face)).id() == blocks::NETHERRACK);
            if buried && canvas.block(spot).id() == blocks::NETHERRACK {
                canvas.set(spot, BlockState::new(blocks::FLOWING_LAVA, 0));
            }
        }
    }
}

fn hang_glowstone(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    if !canvas.block(pos).is_air() || canvas.block(pos.up()).id() != blocks::NETHERRACK {
        return;
    }

    let glow = BlockState::new(blocks::GLOWSTONE, 0);
    canvas.set(pos, glow);
    for _ in 0..1500 {
        let (dx, dz) = (random.below(8) - random.below(8), random.below(8) - random.below(8));
        let spot = pos.offset(dx, -random.below(12), dz);
        let touching = || FACES.iter().filter(|face| canvas.block(spot.side(**face)) == glow).count();
        if canvas.block(spot).is_air() && touching() == 1 {
            canvas.set(spot, glow);
        }
    }
}
