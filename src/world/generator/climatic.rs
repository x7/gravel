use super::biome::{self, *};
use super::canvas::Canvas;
use super::decorator;
use super::land::{Frost, Land};
use super::noise::{Lattice, Perlin, Simplex};
use super::shores::{Coat, Crust, Shores};
use super::surface::materials;
use crate::data::blocks::{self, BlockState};
use crate::random::JavaRandom;
use crate::world::chunk::{BIOMES, Chunk};
use crate::world::position::{BlockPos, ChunkPos};

const SEA_LEVEL: i32 = 64;
const FREEZING: f64 = 0.5;
const GRAVEL: BlockState = BlockState::new(blocks::GRAVEL, 0);
const CRUST: Crust = Crust {
    rock: BlockState::new(blocks::STONE, 0),
    sea: BlockState::new(blocks::WATER, 0),
    gravel_above: 3.0,
    roofed: false,
};

pub struct Climatic {
    warmth: Simplex,
    wetness: Simplex,
    wobble: Simplex,
    shores: Shores,
    rough: Perlin,
    woods: Perlin,
}

#[derive(Clone, Copy)]
struct Climate {
    warmth: f64,
    wetness: f64,
}

fn biome_of(climate: Climate) -> u8 {
    let step = |value: f64| (value as f32 * 63.0) as i32 as f32 / 63.0;
    let warmth = step(climate.warmth);
    let wetness = step(climate.wetness) * warmth;
    match (warmth, wetness) {
        (..0.1, _) => TUNDRA,
        (..0.5, ..0.2) => TUNDRA,
        (..0.95, ..0.2) => GRASSLAND,
        (_, ..0.2) => DESERT,
        (..0.7, _) if wetness > 0.5 => SWAMP,
        (..0.5, _) => TAIGA,
        (..0.97, ..0.35) => SHRUBLAND,
        (..0.97, _) => FOREST,
        (_, ..0.45) => PLAINS,
        (_, ..0.9) => SEASONAL_FOREST,
        _ => RAINFOREST,
    }
}

impl Climatic {
    pub fn new(seed: i64, random: &mut JavaRandom) -> (Self, Perlin) {
        let simplex = |salt: i64, octaves: usize| Simplex::new(&mut JavaRandom::new(seed.wrapping_mul(salt)), octaves);
        let shores = Shores::new(random);
        let rough = Perlin::new(random, 10);
        let depth = Perlin::new(random, 16);
        let land = Climatic {
            warmth: simplex(9871, 4),
            wetness: simplex(39811, 4),
            wobble: simplex(543321, 2),
            shores,
            rough,
            woods: Perlin::new(random, 8),
        };

        (land, depth)
    }

    fn climates(&self, x: i32, z: i32) -> [Climate; BIOMES] {
        let warmth = self.warmth.ripples(x, z, 0.025, 0.25);
        let wetness = self.wetness.ripples(x, z, 0.05, 1.0 / 3.0);
        let wobble = self.wobble.ripples(x, z, 0.25, 0.5882352941176471);

        std::array::from_fn(|idx| {
            let wobble = wobble[idx] * 1.1 + 0.5;
            let chill = 1.0 - ((warmth[idx] * 0.15 + 0.7) * 0.99 + wobble * 0.01);
            let wetness = (wetness[idx] * 0.15 + 0.5) * 0.998 + wobble * 0.002;
            Climate {
                warmth: (1.0 - chill * chill).clamp(0.0, 1.0),
                wetness: wetness.clamp(0.0, 1.0),
            }
        })
    }

    fn thickness_of_woods(&self, corner: BlockPos) -> f64 {
        let spot = Lattice {
            start: [corner.x, corner.z, 0],
            size: [1, 2, 1],
            scale: [0.5; 3],
        };

        self.woods.sample(spot)[0]
    }
}

impl Land for Climatic {
    fn sea_level(&self) -> i32 {
        SEA_LEVEL
    }

    fn biomes(&self, pos: ChunkPos) -> [u8; BIOMES] {
        self.climates(pos.x * 16, pos.z * 16).map(biome_of)
    }

    fn shapes(&self, pos: ChunkPos, lifts: &[f64]) -> Vec<(f64, f64)> {
        let climates = self.climates(pos.x * 16, pos.z * 16);
        let rough = self.rough.sample(Lattice {
            start: [pos.x * 4, 0, pos.z * 4],
            size: [5, 1, 5],
            scale: [1.121, 1.0, 1.121],
        });
        let shapes = lifts.iter().enumerate().map(|(column, lift)| {
            let (x, z) = (column / 5 * 3 + 1, column % 5 * 3 + 1);
            let climate = climates[z << 4 | x];
            let dryness = (1.0 - climate.warmth * climate.wetness).powi(2).powi(2);
            let bumps = ((rough[column] + 256.0) / 512.0 * (1.0 - dryness)).clamp(0.0, 1.0);
            let bumps = [bumps, 0.0][(*lift < 0.0) as usize] + 0.5;

            (bumps, lift * 17.0 / 16.0)
        });

        shapes.collect()
    }

    fn paint(&self, chunk: &mut Chunk, random: &mut JavaRandom) {
        let climates = self.climates(chunk.pos.x * 16, chunk.pos.z * 16);
        let cold = (0..BIOMES).filter(|idx| climates[*idx].warmth < FREEZING);
        for (x, z) in cold.map(|idx| (idx & 15, idx >> 4)) {
            if chunk.block(x, SEA_LEVEL - 1, z).is_water() {
                chunk.set_block(x, SEA_LEVEL - 1, z, BlockState::new(blocks::ICE, 0));
            }
        }

        let biomes = chunk.biomes;
        self.shores.paint(chunk, random, &CRUST, |spot, beach| {
            let (top, soil) = materials(biomes[spot]);
            let shore: Coat = match (beach.sandy, beach.stony) {
                (true, _) => [BlockState::new(blocks::SAND, 0); 2],
                (_, true) => [BlockState::AIR, GRAVEL],
                _ => [top, soil],
            };
            [[top, soil], shore]
        });
    }

    fn plant(&self, canvas: &mut Canvas, biome: u8, random: &mut JavaRandom) {
        let woods = self.thickness_of_woods(canvas.corner);
        decorator::decorate_early(canvas, biome, woods, random);
    }

    fn warmth(&self, biome: u8, _: BlockPos) -> f32 {
        biome::climate(biome).0
    }

    fn frost(&self, corner: BlockPos) -> Frost<'_> {
        let climates = self.climates(corner.x, corner.z);

        Box::new(move |_, pos| {
            let idx = (pos.z - corner.z) * 16 + pos.x - corner.x;
            let height = (pos.y - SEA_LEVEL) as f64 / 64.0;
            climates[idx as usize].warmth - height * 0.3 < FREEZING
        })
    }

    fn home(&self, _: &mut JavaRandom) -> (i32, i32) {
        (0, 0)
    }

    fn home_soil(&self) -> u16 {
        blocks::SAND
    }
}
