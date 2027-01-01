use std::sync::LazyLock;

use super::biome;
use super::canvas::Canvas;
use super::decorator;
use super::land::{Frost, Land, square};
use super::layers::{Area, Layers};
use super::noise::{Perlin, Simplex};
use super::surface::{Grain, SEA_LEVEL, Surface};
use crate::data::blocks;
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::chunk::{BIOMES, Chunk};
use crate::world::position::{BlockPos, ChunkPos};

static WEIGHTS: LazyLock<[f32; 25]> = LazyLock::new(|| {
    std::array::from_fn(|idx| {
        let (dx, dz) = (idx as i32 % 5 - 2, idx as i32 / 5 - 2);
        10.0 / ((dx * dx + dz * dz) as f32 + 0.2).sqrt()
    })
});

pub struct Layered {
    seed: i64,
    layers: Layers,
    surface: Surface,
}

fn land_shape(biomes: &[u8], x: usize, z: usize) -> (f64, f64) {
    let middle = biome::shape_of(biomes[(z + 2) * 10 + x + 2]).height;
    let (mut bumps, mut height, mut total) = (0.0f32, 0.0f32, 0.0f32);
    for idx in 0..25 {
        let (dx, dz) = (idx / 5, idx % 5);
        let shape = biome::shape_of(biomes[(z + dz) * 10 + x + dx]);
        let mut weight = WEIGHTS[idx] / (shape.height + 2.0);
        if shape.height > middle {
            weight /= 2.0;
        }

        bumps += shape.bumps * weight;
        height += shape.height * weight;
        total += weight;
    }

    let bumps = bumps / total * 0.9 + 0.1;
    let height = (height / total * 4.0 - 1.0) / 8.0;

    (bumps as f64, height as f64)
}

impl Layered {
    pub fn new(seed: i64, random: &mut JavaRandom) -> (Self, Perlin) {
        let grain = match rules().ground.classic {
            true => Grain::Rough(Perlin::new(random, 4)),
            false => Grain::Smooth(Simplex::new(random, 4)),
        };
        Perlin::new(random, 10);
        let land = Layered {
            seed,
            layers: Layers::new(seed),
            surface: Surface::new(seed, grain),
        };

        (land, Perlin::new(random, 16))
    }
}

impl Land for Layered {
    fn sea_level(&self) -> i32 {
        SEA_LEVEL
    }

    fn biomes(&self, pos: ChunkPos) -> [u8; BIOMES] {
        self.layers.fine(square(pos.x * 16, pos.z * 16, 16)).try_into().unwrap()
    }

    fn biome(&self, x: i32, z: i32) -> u8 {
        self.layers.fine(square(x, z, 1))[0]
    }

    fn biomes_near(&self, x: i32, z: i32, reach: i32) -> Vec<u8> {
        let (left, back) = ((x - reach) >> 2, (z - reach) >> 2);

        self.layers.coarse(Area {
            x: left,
            z: back,
            width: ((x + reach) >> 2) - left + 1,
            depth: ((z + reach) >> 2) - back + 1,
        })
    }

    fn shapes(&self, pos: ChunkPos, lifts: &[f64]) -> Vec<(f64, f64)> {
        let biomes = self.layers.coarse(square(pos.x * 4 - 2, pos.z * 4 - 2, 10));
        let shapes = lifts.iter().enumerate().map(|(column, lift)| {
            let (bumps, height) = land_shape(&biomes, column / 5, column % 5);
            (bumps, (height + lift * 0.2) * 8.5 / 8.0)
        });

        shapes.collect()
    }

    fn paint(&self, chunk: &mut Chunk, random: &mut JavaRandom) {
        self.surface.paint(chunk, random);
    }

    fn plant(&self, canvas: &mut Canvas, biome: u8, random: &mut JavaRandom) {
        decorator::decorate(canvas, biome, self.seed, random);
    }

    fn warmth(&self, biome: u8, pos: BlockPos) -> f32 {
        let blended = self.layers.warmths(square(pos.x, pos.z, 1));

        blended.first().copied().unwrap_or_else(|| self.surface.warmth(biome, pos.x, pos.y, pos.z))
    }

    fn frost(&self, corner: BlockPos) -> Frost<'_> {
        let warmths = self.layers.warmths(square(corner.x, corner.z, 16));

        Box::new(move |biome, pos| {
            let idx = (pos.z - corner.z) * 16 + pos.x - corner.x;
            let usual = || self.surface.warmth(biome, pos.x, pos.y, pos.z);
            warmths.get(idx as usize).copied().unwrap_or_else(usual) <= 0.15
        })
    }

    fn home(&self, random: &mut JavaRandom) -> (i32, i32) {
        let friendly = |biome: u8| rules().ground.homes.contains(&biome);

        self.layers.pick((0, 0), 256, random, friendly).unwrap_or_default()
    }

    fn home_soil(&self) -> u16 {
        blocks::GRASS
    }
}
