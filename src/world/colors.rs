use super::World;
use super::position::BlockPos;
use crate::data::blocks::{self, BlockState};

const GRASS: u8 = 1;
const SAND: u8 = 2;
const CLOTH: u8 = 3;
const RED: u8 = 4;
const ICE: u8 = 5;
const IRON: u8 = 6;
const LEAVES: u8 = 7;
const WHITE: u8 = 8;
const CLAY: u8 = 9;
const DIRT: u8 = 10;
const STONE: u8 = 11;
const WATER: u8 = 12;
const WOOD: u8 = 13;
const QUARTZ: u8 = 14;
const ORANGE: u8 = 15;
const PURPLE: u8 = 24;
const BROWN: u8 = 26;
const BLACK: u8 = 29;
const PODZOL: u8 = 34;

pub const SIDE: i32 = 128;

fn dyed(meta: u8) -> u8 {
    match meta {
        0 => WHITE,
        7 => 21,
        8 => 22,
        9 => 23,
        10 => PURPLE,
        11..=15 => meta + 14,
        _ => ORANGE + meta - 1,
    }
}

fn planks(meta: u8) -> u8 {
    [WOOD, PODZOL, SAND, DIRT, ORANGE, BROWN][(meta as usize & 7).min(5)]
}

pub fn map_color(state: BlockState) -> u8 {
    let meta = state.meta();
    match state.id() {
        blocks::GRASS | 165 => GRASS,
        1 => [STONE, DIRT, DIRT, QUARTZ, QUARTZ, STONE, STONE, STONE][meta as usize & 7],
        3 => [DIRT, DIRT, PODZOL][meta as usize % 3],
        5 | 125 | 126 => planks(meta),
        8 | 9 => WATER,
        10 | 11 | 46 | 51 | 152 => RED,
        12 => [SAND, ORANGE][meta as usize & 1],
        24 | 43 | 44 | 89 | 121 | 128 => SAND,
        17 => match meta & 12 {
            0 => planks(meta & 3),
            _ => [PODZOL, BROWN, QUARTZ, WOOD][meta as usize & 3],
        },
        162 => [ORANGE, BROWN][meta as usize & 1],
        19 => 18,
        30 => CLOTH,
        18 | 161 | 6 | 31 | 32 | 37..=40 | 59 | 81 | 83 | 103..=106 | 111 | 115 | 127 | 141 | 142 | 175 => LEAVES,
        35 | 95 | 159 | 160 | 171 => dyed(meta),
        41 | 147 => 30,
        42 | 71 | 101 | 117 | 145 | 148 | 167 => IRON,
        45 | 108 => 28,
        49 | 90 | 116 | 122 | 130 | 173 => BLACK,
        57 | 138 | 169 => 31,
        22 => 32,
        133 => 33,
        78 | 80 => WHITE,
        79 | 174 => ICE,
        82 | 97 => CLAY,
        86 | 91 | 123 | 124 | 163 | 172 | 179..=182 | 187 | 192 | 196 => ORANGE,
        87 | 112..=114 | 153 => 35,
        88 | 135 => BROWN,
        99 => DIRT,
        100 => 28,
        110 => PURPLE,
        155 | 156 => QUARTZ,
        168 => 23,
        170 => 18,
        0
        | 20
        | 27
        | 28
        | 50
        | 55
        | 66
        | 69
        | 70
        | 75..=77
        | 92..=94
        | 102
        | 119
        | 131
        | 132
        | 140
        | 143
        | 144
        | 149
        | 150
        | 157
        | 166 => 0,
        25
        | 47
        | 53
        | 54
        | 58
        | 63
        | 64
        | 65
        | 68
        | 72
        | 84
        | 85
        | 96
        | 107
        | 134
        | 136
        | 146
        | 151
        | 164
        | 176..=178
        | 183..=197 => WOOD,
        _ => STONE,
    }
}

impl World {
    fn surface(&self, x: i32, z: i32) -> (i32, BlockState) {
        let start = (self.height(x, z) + 1).min(255);
        let spots = (1..=start).rev().map(|y| (y, self.block(BlockPos::new(x, y, z))));
        let found = spots.into_iter().find(|(_, state)| map_color(*state) != 0);

        found.unwrap_or((0, BlockState::AIR))
    }

    pub fn map_pixel(&self, x: i32, z: i32, scale: i32) -> u8 {
        let step = 1 << scale;
        let (y, state) = self.surface(x, z);
        let checker = ((x / step + z / step) & 1) as f64;
        let color = map_color(state);
        if color == WATER {
            let bottom = (1..y).rev().find(|y| !self.block(BlockPos::new(x, *y, z)).is_liquid()).unwrap_or(0);
            let depth = (y - bottom) as f64 * 0.1 + checker * 0.2;
            return WATER * 4 + [1, 2][(depth < 0.5) as usize] - (depth > 0.9) as u8;
        }

        let rise = y - self.surface(x, z - step).0;
        let slope = rise as f64 * 4.0 / (step + 4) as f64 + (checker - 0.5) * 0.4;

        color * 4 + 1 + (slope > 0.6) as u8 - (slope < -0.6) as u8
    }
}
