use super::biome::END;
use super::noise::{Lattice, Perlin, mix, spread};
use crate::data::blocks::{self, BlockState};
use crate::nbt::Compound;
use crate::random::{JavaRandom, Random};
use crate::world::chunk::Chunk;
use crate::world::level::double_list;
use crate::world::position::ChunkPos;

const LEVELS: usize = 33;
const SCALE: f64 = 684.412;

pub struct EndIsland {
    seed: i64,
    pillars: bool,
    low: Perlin,
    high: Perlin,
    blend: Perlin,
}

impl EndIsland {
    pub fn new(seed: i64, pillars: bool) -> Self {
        let mut random = JavaRandom::new(seed);

        EndIsland {
            seed,
            pillars,
            low: Perlin::new(&mut random, 16),
            high: Perlin::new(&mut random, 16),
            blend: Perlin::new(&mut random, 8),
        }
    }

    fn density(&self, pos: ChunkPos) -> Vec<f64> {
        let (x, z) = (pos.x * 2, pos.z * 2);
        let flat = SCALE * 2.0;
        let lattice = |scale: [f64; 3]| Lattice {
            start: [x, 0, z],
            size: [3, LEVELS, 3],
            scale,
        };
        let blend = self.blend.sample(lattice([flat / 80.0, SCALE / 160.0, flat / 80.0]));
        let low = self.low.sample(lattice([flat, SCALE, flat]));
        let high = self.high.sample(lattice([flat, SCALE, flat]));
        let cells = (0..low.len()).map(|idx| {
            let (column, level) = (idx / LEVELS, (idx % LEVELS) as f64);
            let (dx, dz) = ((x + column as i32 / 3) as f32, (z + column as i32 % 3) as f32);
            let island = (100.0 - (dx * dx + dz * dz).sqrt() * 8.0).clamp(-100.0, 80.0) as f64;
            let amount = ((blend[idx] / 10.0 + 1.0) / 2.0).clamp(0.0, 1.0);
            let density = mix(amount, low[idx] / 512.0, high[idx] / 512.0) - 8.0 + island;
            let roof = ((level - 14.0) / 64.0).clamp(0.0, 1.0);
            let floor = ((8.0 - level) / 7.0).max(0.0);
            let density = density * (1.0 - roof) - 3000.0 * roof;
            density * (1.0 - floor) - 30.0 * floor
        });

        cells.collect()
    }

    pub fn shape(&self, pos: ChunkPos) -> Chunk {
        let mut chunk = Chunk::empty(pos, false);
        chunk.biomes = [END; 256];
        spread(&self.density(pos), [2, 32, 2], [8, 4, 8], |[x, y, z], density| {
            if density > 0.0 {
                chunk.set_block(x, y as i32, z, BlockState::new(blocks::END_STONE, 0));
            }
        });

        chunk
    }

    pub fn generate(&self, pos: ChunkPos) -> Chunk {
        let mut chunk = self.shape(pos);
        if self.pillars {
            self.add_pillar(&mut chunk);
        }

        chunk
    }

    fn add_pillar(&self, chunk: &mut Chunk) {
        let mut random = Random::for_chunk(self.seed, chunk.pos.x, chunk.pos.z, 0x9111);
        let radius = random.between(1, 4);
        let (x, z) = (random.between(radius, 15 - radius), random.between(radius, 15 - radius));
        chunk.rebuild_heights();
        let ground = |chunk: &Chunk, x: i32, z: i32| chunk.height(x as usize, z as usize);
        let base = ground(chunk, x, z);
        let side = radius * 2 + 1;
        let spots: Vec<(i32, i32)> = (0..side * side)
            .map(|idx| (idx % side - radius, idx / side - radius))
            .filter(|(dx, dz)| dx * dx + dz * dz <= radius * radius + 1)
            .map(|(dx, dz)| (x + dx, z + dz))
            .collect();
        let firm = spots.iter().all(|(x, z)| ground(chunk, *x, *z) > base - 4);
        let portal = chunk.pos.x.abs() < 2 && chunk.pos.z.abs() < 2;
        let entrance = chunk.pos.x.abs_diff(6) < 2 && chunk.pos.z.abs() < 2;
        if random.below(5) != 0 || base < 20 || !firm || portal || entrance {
            return;
        }

        let top = base + random.between(6, 37);
        for (x, z) in spots {
            let low = ground(chunk, x, z);
            (low..top).for_each(|y| chunk.set_block(x as usize, y, z as usize, BlockState::new(blocks::OBSIDIAN, 0)));
        }

        chunk.set_block(x as usize, top, z as usize, BlockState::new(blocks::BEDROCK, 0));
        let spot = [
            chunk.pos.x as f64 * 16.0 + x as f64 + 0.5,
            top as f64 + 1.0,
            chunk.pos.z as f64 * 16.0 + z as f64 + 0.5,
        ];
        chunk
            .saved_entities
            .push(Compound::new().with("id", "EnderCrystal").with("Pos", double_list(&spot)));
    }
}
