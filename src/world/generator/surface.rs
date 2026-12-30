use std::sync::LazyLock;

use super::biome::{self, *};
use super::noise::{Lattice, Perlin, Simplex};
use crate::data::blocks::{self, BlockState};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::chunk::Chunk;

pub const SEA_LEVEL: i32 = 63;

const AIR: BlockState = BlockState::AIR;
const STONE: BlockState = BlockState::new(blocks::STONE, 0);
const GRASS: BlockState = BlockState::new(blocks::GRASS, 0);
const DIRT: BlockState = BlockState::new(blocks::DIRT, 0);
const COARSE_DIRT: BlockState = BlockState::new(blocks::DIRT, 1);
const PODZOL: BlockState = BlockState::new(blocks::DIRT, 2);
const SAND: BlockState = BlockState::new(blocks::SAND, 0);
const RED_SAND: BlockState = BlockState::new(blocks::SAND, 1);
const CLAY: BlockState = BlockState::new(blocks::HARDENED_CLAY, 0);
const ORANGE: BlockState = BlockState::new(blocks::STAINED_CLAY, 1);
const WHITE: BlockState = BlockState::new(blocks::STAINED_CLAY, 0);
const YELLOW: u8 = 4;
const SILVER: u8 = 8;
const BROWN: u8 = 12;
const RED: u8 = 14;
const BANDS: usize = 64;

pub static GRASS_NOISE: LazyLock<Simplex> = LazyLock::new(|| Simplex::new(&mut JavaRandom::new(2345), 1));

pub enum Grain {
    Rough(Perlin),
    Smooth(Simplex),
}

impl Grain {
    fn patch(&self, left: i32, back: i32) -> [f64; 256] {
        const SCALE: f64 = 0.0625;

        let noise = match self {
            Grain::Smooth(noise) => return noise.patch(left, back, SCALE),
            Grain::Rough(noise) => noise.sample(Lattice {
                start: [left, back, 0],
                size: [16, 16, 1],
                scale: [SCALE; 3],
            }),
        };

        std::array::from_fn(|idx| noise[(idx & 15) * 16 + (idx >> 4)])
    }
}

pub struct Surface {
    grain: Grain,
    warmth: Simplex,
    band_shift: Simplex,
    bands: [BlockState; BANDS],
    pillars: Simplex,
    pillar_tops: Simplex,
}

#[derive(Clone, Copy)]
struct Column {
    x: usize,
    z: usize,
    across: i32,
    along: i32,
    noise: f64,
    biome: u8,
}

pub fn sandstone_under(sand: BlockState) -> u16 {
    [blocks::SANDSTONE, blocks::RED_SANDSTONE][(sand.meta() == 1 && rules().ground.red_sandstone) as usize]
}

pub fn materials(biome: u8) -> (BlockState, BlockState) {
    match biome {
        DESERT | DESERT_HILLS | 130 | BEACH | COLD_BEACH => (SAND, SAND),
        MUSHROOM_ISLAND | MUSHROOM_SHORE => (BlockState::new(blocks::MYCELIUM, 0), DIRT),
        STONE_BEACH => (STONE, STONE),
        ICE_SPIKES => (BlockState::new(blocks::SNOW, 0), DIRT),
        _ if family(biome) == MESA => (RED_SAND, WHITE),
        _ => (GRASS, DIRT),
    }
}

fn varied_materials(biome: u8, noise: f64) -> (BlockState, BlockState) {
    match biome {
        _ if rules().ground.classic => materials(biome),
        131 | 162 if !(-1.0..=2.0).contains(&noise) => {
            let gravel = BlockState::new(blocks::GRAVEL, 0);
            (gravel, gravel)
        }
        EXTREME_HILLS | 131 | 162 if noise > 1.0 => (STONE, STONE),
        MEGA_TAIGA | MEGA_TAIGA_HILLS | 160 | 161 if noise > 1.75 => (COARSE_DIRT, DIRT),
        MEGA_TAIGA | MEGA_TAIGA_HILLS | 160 | 161 if noise > -0.95 => (PODZOL, DIRT),
        163 | 164 if noise > 1.75 => (STONE, STONE),
        163 | 164 if noise > -0.5 => (COARSE_DIRT, DIRT),
        _ => materials(biome),
    }
}

fn set_band(bands: &mut [BlockState; BANDS], index: usize, color: u8) {
    if let Some(band) = bands.get_mut(index) {
        *band = BlockState::new(blocks::STAINED_CLAY, color);
    }
}

fn mesa_bands(random: &mut JavaRandom) -> [BlockState; BANDS] {
    let mut ret = [CLAY; BANDS];
    let mut idx = 0;
    while idx < BANDS {
        idx += random.below(5) as usize + 1;
        set_band(&mut ret, idx, 1);
        idx += 1;
    }

    for (color, least) in [(YELLOW, 1), (BROWN, 2), (RED, 1)] {
        for _ in 0..random.below(4) + 2 {
            let height = random.below(3) as usize + least;
            let start = random.below(64) as usize;
            (start..start + height).for_each(|idx| set_band(&mut ret, idx, color));
        }
    }

    let mut spot = 0;
    for _ in 0..random.below(3) + 3 {
        spot += random.below(16) as usize + 4;
        if spot >= BANDS {
            continue;
        }

        set_band(&mut ret, spot, 0);
        if spot > 1 && random.bool() {
            set_band(&mut ret, spot - 1, SILVER);
        }

        if spot < 63 && random.bool() {
            set_band(&mut ret, spot + 1, SILVER);
        }
    }

    ret
}

impl Surface {
    pub fn new(seed: i64, grain: Grain) -> Self {
        let mut banded = JavaRandom::new(seed);
        let band_shift = Simplex::new(&mut banded, 1);
        let bands = mesa_bands(&mut banded);
        let mut pillared = JavaRandom::new(seed);

        Surface {
            grain,
            warmth: Simplex::new(&mut JavaRandom::new(1234), 1),
            band_shift,
            bands,
            pillars: Simplex::new(&mut pillared, 4),
            pillar_tops: Simplex::new(&mut pillared, 1),
        }
    }

    pub fn warmth(&self, biome: u8, x: i32, y: i32, z: i32) -> f32 {
        let base = biome::shape_of(biome).warmth;
        if y <= 64 || rules().ground.classic {
            return base;
        }

        let wobble = (self.warmth.at(x as f64 / 8.0, z as f64 / 8.0) * 4.0) as f32;

        base - (wobble + y as f32 - 64.0) * 0.05 / 30.0
    }

    pub fn paint(&self, chunk: &mut Chunk, random: &mut JavaRandom) {
        let (left, back) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let grain = self.grain.patch(left, back);
        for idx in 0..256usize {
            let (x, z) = (idx & 15, idx >> 4);
            let column = Column {
                x,
                z,
                across: left + z as i32,
                along: back + x as i32,
                noise: grain[idx],
                biome: chunk.biomes[idx],
            };
            if family(column.biome) == MESA {
                self.paint_mesa(chunk, column, random);
                continue;
            }

            if base(column.biome) == SWAMP && rules().ground.swamp_puddles {
                self.add_puddle(chunk, column);
            }

            self.paint_column(chunk, column, random);
        }
    }

    fn add_puddle(&self, chunk: &mut Chunk, column: Column) {
        let noise = GRASS_NOISE.at(column.across as f64 * 0.25, column.along as f64 * 0.25);
        let (x, z) = (column.x, column.z);
        let top = (0..256).rev().find(|y| !chunk.block(x, *y, z).is_air());
        if noise <= 0.0 || top != Some(62) || chunk.block(x, 62, z).is_water() {
            return;
        }

        chunk.set_block(x, 62, z, BlockState::new(blocks::WATER, 0));
        if noise < 0.12 {
            chunk.set_block(x, 63, z, BlockState::new(blocks::WATERLILY, 0));
        }
    }

    fn paint_column(&self, chunk: &mut Chunk, column: Column, random: &mut JavaRandom) {
        let Column { x, z, biome, noise, .. } = column;
        let (surface, soil) = varied_materials(biome, noise);
        let (mut top, mut filler) = (surface, soil);
        let thickness = (noise / 3.0 + 3.0 + random.double() * 0.25) as i32;
        let mut depth = -1;
        let classic = rules().ground.classic;
        for y in (0..rules().ground.ceiling).rev() {
            if y <= random.below(5) {
                chunk.set_block(x, y, z, BlockState::new(blocks::BEDROCK, 0));
                continue;
            }

            let block = chunk.block(x, y, z);
            if block != STONE {
                depth = [depth, -1][block.is_air() as usize];
                continue;
            }

            if depth > 0 {
                depth -= 1;
                chunk.set_block(x, y, z, filler);
                if depth == 0 && filler.id() == blocks::SAND {
                    depth = random.below(4) + [(y - SEA_LEVEL).max(0), 0][classic as usize];
                    filler = BlockState::new(sandstone_under(filler), 0);
                }

                continue;
            }

            if depth == 0 {
                continue;
            }

            if thickness <= 0 {
                (top, filler) = (AIR, STONE);
            }

            if thickness > 0 && (SEA_LEVEL - 4..=SEA_LEVEL + 1).contains(&y) {
                (top, filler) = (surface, soil);
            }

            if y < SEA_LEVEL && top.is_air() {
                let frozen = self.warmth(biome, column.across, y, column.along) < 0.15;
                top = BlockState::new([blocks::WATER, blocks::ICE][frozen as usize], 0);
            }

            depth = thickness;
            if y >= SEA_LEVEL - 1 {
                chunk.set_block(x, y, z, top);
                continue;
            }

            if classic || y >= SEA_LEVEL - 7 - thickness {
                chunk.set_block(x, y, z, filler);
                continue;
            }

            (top, filler) = (AIR, STONE);
            chunk.set_block(x, y, z, BlockState::new(blocks::GRAVEL, 0));
        }
    }

    fn band(&self, column: Column, y: i32) -> BlockState {
        let spot = column.across as f64 / 512.0;
        let shift = (self.band_shift.at(spot, spot) * 2.0 + 0.5).floor() as i32;

        self.bands[((y + shift + 64) % 64) as usize]
    }

    fn pillar_height(&self, column: Column) -> f64 {
        let x = (column.across & -16) + (column.along & 15);
        let z = (column.along & -16) + (column.across & 15);
        let (x, z) = (x as f64, z as f64);
        let size = column.noise.abs().min(self.pillars.at(x * 0.25, z * 0.25));
        if column.biome != MESA_BRYCE || size <= 0.0 {
            return 0.0;
        }

        let limit = (self.pillar_tops.at(x / 512.0, z / 512.0).abs() * 50.0).ceil() + 14.0;

        (size * size * 2.5).min(limit) + 64.0
    }

    fn paint_mesa(&self, chunk: &mut Chunk, column: Column, random: &mut JavaRandom) {
        let Column { x, z, noise, .. } = column;
        let pillar = self.pillar_height(column) as i32;
        let thickness = (noise / 3.0 + 3.0 + random.double() * 0.25) as i32;
        let pale = (noise / 3.0 * std::f64::consts::PI).cos() > 0.0;
        let (mut filler, mut depth, mut sandy) = (WHITE, -1, false);
        for y in (0..256).rev() {
            if y < pillar && chunk.block(x, y, z).is_air() {
                chunk.set_block(x, y, z, STONE);
            }

            if y <= random.below(5) {
                chunk.set_block(x, y, z, BlockState::new(blocks::BEDROCK, 0));
                continue;
            }

            let block = chunk.block(x, y, z);
            if block != STONE || depth == 0 {
                depth = [depth, -1][block.is_air() as usize];
                continue;
            }

            if depth > 0 {
                depth -= 1;
                chunk.set_block(x, y, z, [self.band(column, y), ORANGE][sandy as usize]);
                continue;
            }

            if thickness <= 0 {
                filler = STONE;
            }

            if thickness > 0 && (SEA_LEVEL - 4..=SEA_LEVEL + 1).contains(&y) {
                filler = WHITE;
            }

            depth = thickness + (y - SEA_LEVEL).max(0);
            sandy = (SEA_LEVEL - 1..=SEA_LEVEL + 3 + thickness).contains(&y);
            let wooded = base(column.biome) == MESA_PLATEAU_WOODS && y > 86 + thickness * 2;
            let paint = match y {
                _ if y < SEA_LEVEL - 1 && filler == WHITE => ORANGE,
                _ if y < SEA_LEVEL - 1 => filler,
                _ if wooded => [GRASS, COARSE_DIRT][pale as usize],
                _ if sandy => RED_SAND,
                64..=127 if pale => CLAY,
                64..=127 => self.band(column, y),
                _ => ORANGE,
            };
            sandy &= !wooded;
            chunk.set_block(x, y, z, paint);
        }
    }
}
