use std::sync::Arc;

use super::canvas::{Canvas, is_firm};
use super::caves;
use super::climatic::Climatic;
use super::features;
use super::land::Land;
use super::layered::Layered;
use super::noise::{Lattice, Perlin, mix, spread};
use super::stages::{Stages, Terrain};
use super::structures::{OVERWORLD, Site, Structures};
use super::surface::SEA_LEVEL;
use super::trees::Ground;
use crate::data::blocks::{self, BlockState};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::chunk::{BIOMES, Chunk};
use crate::world::position::{BlockPos, ChunkPos};

const SCALE: f64 = 684.412;

pub struct Overworld {
    seed: i64,
    land: Box<dyn Land>,
    low: Perlin,
    high: Perlin,
    blend: Perlin,
    depth: Perlin,
    stages: Stages,
}

fn lift(noise: f64) -> f64 {
    let noise = noise / 8000.0;
    let noise = [noise, -noise * 0.3][(noise < 0.0) as usize] * 3.0 - 2.0;
    if noise < 0.0 {
        return (noise / 2.0).max(-1.0) / 1.4 / 2.0;
    }

    noise.min(1.0) / 8.0
}

fn boxed(made: (impl Land + 'static, Perlin)) -> (Box<dyn Land>, Perlin) {
    (Box::new(made.0), made.1)
}

impl Overworld {
    pub fn new(seed: i64, structures: bool) -> Self {
        let mut random = JavaRandom::new(seed);
        let low = Perlin::new(&mut random, 16);
        let high = Perlin::new(&mut random, 16);
        let blend = Perlin::new(&mut random, 8);
        let climatic = rules().ground.climatic;
        let (land, depth): (Box<dyn Land>, Perlin) = match climatic {
            true => boxed(Climatic::new(seed, &mut random)),
            false => boxed(Layered::new(seed, &mut random)),
        };

        Overworld {
            seed,
            land,
            low,
            high,
            blend,
            depth,
            stages: Stages::new((structures && !climatic).then(|| Structures::new(seed, OVERWORLD))),
        }
    }

    fn freeze(&self, canvas: &mut Canvas) {
        let corner = canvas.corner.offset(8, 0, 8);
        let frost = self.land.frost(corner);
        for idx in 0..256 {
            let (x, z) = (corner.x + (idx & 15), corner.z + (idx >> 4));
            let stops = |y: &i32| {
                let state = canvas.block(BlockPos::new(x, *y, z));
                is_firm(state) || state.is_liquid()
            };
            let top = BlockPos::new(x, (0..256).rev().find(stops).unwrap_or(-1), z);
            let cold = |pos: BlockPos| frost(canvas.biome(x, z), pos);
            let ground = canvas.block(top);
            if ground.is_water() {
                if ground.meta() == 0 && !rules().ground.climatic && cold(top) {
                    canvas.set(top, BlockState::new(blocks::ICE, 0));
                }

                continue;
            }

            let slippery = matches!(ground.id(), blocks::ICE | blocks::PACKED_ICE);
            let firm = (ground.is_cube() || ground.is_leaves()) && !slippery;
            if firm && cold(top.up()) {
                canvas.put_in_air(top.up(), BlockState::new(blocks::SNOW_LAYER, 0));
            }
        }
    }

    fn density(&self, pos: ChunkPos) -> Vec<f64> {
        let (x, z) = (pos.x * 4, pos.z * 4);
        let ceiling = rules().ground.ceiling;
        let levels = ceiling as usize / 8 + 1;
        let lattice = |scale: [f64; 3]| Lattice {
            start: [x, 0, z],
            size: [5, levels, 5],
            scale,
        };
        let depth = self.depth.sample(Lattice {
            size: [5, 1, 5],
            ..lattice([200.0, 1.0, 200.0])
        });
        let lifts: Vec<f64> = depth.into_iter().map(lift).collect();
        let shapes = self.land.shapes(pos, &lifts);
        let blend = self.blend.sample(lattice([SCALE / 80.0, SCALE / 160.0, SCALE / 80.0]));
        let low = self.low.sample(lattice([SCALE; 3]));
        let high = self.high.sample(lattice([SCALE; 3]));
        let mut ret = Vec::with_capacity(low.len());
        for idx in 0..low.len() {
            let (column, level) = (idx / levels, idx % levels);
            let (bumps, height) = shapes[column];
            let gap = (level as f64 - (8.5 + height * 4.0)) * 12.0 * 128.0 / ceiling as f64 / bumps;
            let gap = [gap, gap * 4.0][(gap < 0.0) as usize];
            let amount = ((blend[idx] / 10.0 + 1.0) / 2.0).clamp(0.0, 1.0);
            let density = mix(amount, low[idx] / 512.0, high[idx] / 512.0) - gap;
            let fading = ((level as f64 - (levels - 4) as f64) / 3.0).max(0.0);
            ret.push(density * (1.0 - fading) - 10.0 * fading);
        }

        ret
    }

    pub fn find_spawn(&self) -> BlockPos {
        let mut random = JavaRandom::new(self.seed);
        let (mut x, mut z) = self.land.home(&mut random);
        for _ in 0..1000 {
            if let Some(spawn) = self.homely_spot(x, z) {
                return spawn;
            }

            x += random.below(64) - random.below(64);
            z += random.below(64) - random.below(64);
        }

        BlockPos::new(x, self.surface(x, z).0, z)
    }

    pub fn biomes(&self, pos: ChunkPos) -> [u8; BIOMES] {
        self.land.biomes(pos)
    }

    pub fn warmth(&self, biome: u8, pos: BlockPos) -> f32 {
        self.land.warmth(biome, pos)
    }

    fn homely_spot(&self, x: i32, z: i32) -> Option<BlockPos> {
        let chunk = self.bare(ChunkPos::new(x >> 4, z >> 4));
        let at = |y: i32| chunk.block(x as usize & 15, y, z as usize & 15);
        let top = (SEA_LEVEL..255).find(|y| at(y + 1).is_air())?;

        (at(top).id() == self.land.home_soil()).then(|| BlockPos::new(x, top + 1, z))
    }
}

impl Terrain for Overworld {
    fn stages(&self) -> &Stages {
        &self.stages
    }

    fn shape(&self, pos: ChunkPos) -> Chunk {
        let mut chunk = Chunk::empty(pos, true);
        spread(&self.density(pos), [4, rules().ground.ceiling as usize / 8, 4], [4, 8, 4], |[x, y, z], density| {
            let y = y as i32;
            if density > 0.0 {
                return chunk.set_block(x, y, z, BlockState::new(blocks::STONE, 0));
            }

            if y < self.land.sea_level() {
                chunk.set_block(x, y, z, BlockState::new(blocks::WATER, 0));
            }
        });

        chunk.biomes = self.biomes(pos);
        self.land.paint(&mut chunk, &mut JavaRandom::for_ground(pos.x, pos.z));
        caves::carve(&mut chunk, self.seed);
        chunk.rebuild_heights();

        chunk
    }

    fn dice(&self, origin: ChunkPos) -> JavaRandom {
        JavaRandom::for_features(self.seed, origin.x, origin.z)
    }

    fn decorate(&self, canvas: &mut Canvas, random: &mut JavaRandom, village: bool) {
        let corner = canvas.corner;
        let ceiling = rules().ground.ceiling;
        let biome = canvas.biome(corner.x + 16, corner.z + 16);
        let wet = rules().ground.deserts_have_lakes || !features::is_dry(biome);
        let lakes = rules().ground.lakes && !village;
        if wet && lakes && random.below(4) == 0 {
            let (dx, dy, dz) = (random.below(16) + 8, random.below(ceiling), random.below(16) + 8);
            features::lake(canvas, corner.offset(dx, dy, dz), blocks::WATER, random);
        }

        if lakes && random.below(8) == 0 {
            let dx = random.below(16) + 8;
            let limit = random.below(ceiling - 8) + 8;
            let (dy, dz) = (random.below(limit), random.below(16) + 8);
            if dy < self.land.sea_level() || random.below(10) == 0 {
                features::lake(canvas, corner.offset(dx, dy, dz), blocks::LAVA, random);
            }
        }

        for _ in 0..8 {
            let (dx, dy, dz) = (random.below(16) + 8, random.below(ceiling), random.below(16) + 8);
            features::dungeon(canvas, corner.offset(dx, dy, dz), random);
        }

        self.land.plant(canvas, biome, random);
        self.freeze(canvas);
    }
}

impl Site for Overworld {
    fn ground(&self, pos: ChunkPos) -> Arc<Chunk> {
        self.bare(pos)
    }

    fn surface(&self, x: i32, z: i32) -> (i32, BlockState) {
        let chunk = self.bare(ChunkPos::new(x >> 4, z >> 4));
        let (x, z) = (x as usize & 15, z as usize & 15);
        let height = chunk.height(x, z);

        (height, chunk.block(x, height - 1, z))
    }

    fn biome(&self, x: i32, z: i32) -> u8 {
        self.land.biome(x, z)
    }

    fn biomes_near(&self, x: i32, z: i32, reach: i32) -> Vec<u8> {
        self.land.biomes_near(x, z, reach)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::current;
    use crate::world::generator::end::EndIsland;
    use crate::world::generator::nether::Nether;

    fn checksum(chunk: &Chunk) -> u32 {
        let blocks = (0..65536usize).map(|idx| chunk.block(idx & 15, (idx >> 8) as i32, idx >> 4 & 15));

        blocks.fold(0, |sum: u32, state| sum.wrapping_mul(31).wrapping_add(state.0 as u32))
    }

    #[test]
    fn spawn_is_where_the_real_game_puts_it() {
        let ground = &rules().ground;
        let known = match (ground.classic, ground.jungles) {
            _ if ground.turned_shores => [(12, 87, -82), (1, 40, 0), (20261, 19, -160), (77, 64, -3)],
            _ if ground.climatic => [(12, 87, -82), (1, 40, 0), (20261, 19, -160), (77, 135, -64)],
            _ if !ground.has_cold_zones => [(12, 22, 244), (1, -104, 248), (20261, 53, 305), (77, 248, 256)],
            _ if !ground.hills_and_beaches => [(12, 46, 304), (1, -256, 252), (20261, -60, 252), (77, 248, 252)],
            (true, false) => [(12, 132, 252), (1, -252, 232), (20261, 28, -134), (77, 152, 256)],
            (true, true) => [(12, -157, 235), (1, 188, 252), (20261, -76, 248), (77, 16, 84)],
            _ => [
                (12, -128, 252),
                (-4530634556500121041, 236, 224),
                (2151901553968352745, -156, 244),
                (8091867987493326313, 20, -124),
            ],
        };
        for (seed, x, z) in known {
            let spawn = Overworld::new(seed, true).find_spawn();
            assert_eq!((spawn.x, spawn.z), (x, z), "seed {seed}");
        }
    }

    #[test]
    fn trees_of_a_chunk_agree_in_beta_1_1() {
        let expected = match current().name {
            "b1.0.2" | "b1.1_01" | "b1.1_02" => 1208543952,
            "b1.2_01" => 2162215344,
            _ => return,
        };

        assert_eq!(checksum(&Overworld::new(12, false).generate(ChunkPos::new(3, -7))), expected);
    }

    #[test]
    fn terrain_stays_as_compared_with_the_real_game() {
        let pos = ChunkPos::new(-8, 15);
        let sums = [
            checksum(&Overworld::new(12, false).bare(pos)),
            checksum(&Overworld::new(12, false).generate(pos)),
            checksum(&Nether::new(12, false).bare(pos)),
            checksum(&EndIsland::new(12, false).shape(ChunkPos::new(1, 2))),
        ];
        let expected = match current().name {
            "a1.2.1_01" | "a1.2.2" | "a1.2.3_04" | "a1.2.4_01" | "a1.2.5" => {
                [2053655104, 2763528608, 2251720192, 1267684256]
            }
            "a1.2.6" | "b1.0.2" | "b1.1_01" | "b1.1_02" | "b1.2_01" => [2053655104, 3581267792, 2251720192, 1267684256],
            "b1.3_01" | "b1.4_01" | "b1.5_01" => [4084527424, 334141104, 2562389504, 1267684256],
            "b1.6.6" | "b1.7.3" => [4084527424, 3592962608, 2562389504, 1267684256],
            "b1.8.1" => [1198821072, 4110976704, 3142882096, 1267684256],
            "1.0" => [1198821072, 786246464, 3142882096, 1267684256],
            "1.1" => [2121613296, 2008481312, 3142882096, 1267684256],
            "1.2.3" | "1.2.5" => [2706880960, 2052756396, 3142882096, 1267684256],
            "1.3.2" | "1.4.2" | "1.4.3" | "1.4.5" | "1.4.7" => [2706880960, 3763902487, 3142882096, 1267684256],
            "1.5.1" | "1.5.2" | "1.6.1" | "1.6.2" | "1.6.4" => [2706880960, 3763902487, 2422478976, 1267684256],
            "1.7.5" | "1.7.10" => [4148638112, 3050225444, 2422478976, 1267684256],
            _ => [1399721392, 2076323292, 2422478976, 1267684256],
        };
        assert_eq!(sums, expected);
    }

    #[test]
    fn chunks_do_not_depend_on_the_order_they_are_made_in() {
        let (first, second) = (Overworld::new(5, true), Overworld::new(5, true));
        let spots: Vec<ChunkPos> = ChunkPos::new(3, -9).around(2).collect();
        let forward: Vec<u32> = spots.iter().map(|pos| checksum(&first.generate(*pos))).collect();
        let mut backward: Vec<u32> = spots.iter().rev().map(|pos| checksum(&second.generate(*pos))).collect();
        backward.reverse();
        assert_eq!(forward, backward);
    }
}
