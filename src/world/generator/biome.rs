use crate::version::rules;

pub const OCEAN: u8 = 0;
pub const PLAINS: u8 = 1;
pub const DESERT: u8 = 2;
pub const EXTREME_HILLS: u8 = 3;
pub const FOREST: u8 = 4;
pub const TAIGA: u8 = 5;
pub const SWAMP: u8 = 6;
pub const RIVER: u8 = 7;
pub const HELL: u8 = 8;
pub const END: u8 = 9;
pub const FROZEN_OCEAN: u8 = 10;
pub const FROZEN_RIVER: u8 = 11;
pub const ICE_PLAINS: u8 = 12;
pub const ICE_MOUNTAINS: u8 = 13;
pub const MUSHROOM_ISLAND: u8 = 14;
pub const MUSHROOM_SHORE: u8 = 15;
pub const BEACH: u8 = 16;
pub const DESERT_HILLS: u8 = 17;
pub const FOREST_HILLS: u8 = 18;
pub const TAIGA_HILLS: u8 = 19;
pub const EXTREME_HILLS_EDGE: u8 = 20;
pub const JUNGLE: u8 = 21;
pub const JUNGLE_HILLS: u8 = 22;
pub const JUNGLE_EDGE: u8 = 23;
pub const DEEP_OCEAN: u8 = 24;
pub const STONE_BEACH: u8 = 25;
pub const COLD_BEACH: u8 = 26;
pub const BIRCH_FOREST: u8 = 27;
pub const BIRCH_HILLS: u8 = 28;
pub const ROOFED_FOREST: u8 = 29;
pub const COLD_TAIGA: u8 = 30;
pub const COLD_TAIGA_HILLS: u8 = 31;
pub const MEGA_TAIGA: u8 = 32;
pub const MEGA_TAIGA_HILLS: u8 = 33;
pub const EXTREME_HILLS_WOODS: u8 = 34;
pub const SAVANNA: u8 = 35;
pub const SAVANNA_PLATEAU: u8 = 36;
pub const MESA: u8 = 37;
pub const MESA_PLATEAU_WOODS: u8 = 38;
pub const MESA_PLATEAU: u8 = 39;
pub const RAINFOREST: u8 = 40;
pub const SEASONAL_FOREST: u8 = 41;
pub const SHRUBLAND: u8 = 42;
pub const TUNDRA: u8 = 43;
pub const GRASSLAND: u8 = 44;
pub const SUNFLOWER_PLAINS: u8 = 129;
pub const FLOWER_FOREST: u8 = 132;
pub const ICE_SPIKES: u8 = 140;
pub const MESA_BRYCE: u8 = 165;

pub struct Shape {
    pub height: f32,
    pub bumps: f32,
    pub warmth: f32,
}

pub const fn shape(height: f32, bumps: f32, warmth: f32) -> Shape {
    Shape { height, bumps, warmth }
}

const COMMON: [Shape; 40] = [
    shape(-1.0, 0.1, 0.5),
    shape(0.125, 0.05, 0.8),
    shape(0.125, 0.05, 2.0),
    shape(1.0, 0.5, 0.2),
    shape(0.1, 0.2, 0.7),
    shape(0.2, 0.2, 0.25),
    shape(-0.2, 0.1, 0.8),
    shape(-0.5, 0.0, 0.5),
    shape(0.1, 0.2, 2.0),
    shape(0.1, 0.2, 0.5),
    shape(-1.0, 0.1, 0.0),
    shape(-0.5, 0.0, 0.0),
    shape(0.125, 0.05, 0.0),
    shape(0.45, 0.3, 0.0),
    shape(0.2, 0.3, 0.9),
    shape(0.0, 0.025, 0.9),
    shape(0.0, 0.025, 0.8),
    shape(0.45, 0.3, 2.0),
    shape(0.45, 0.3, 0.7),
    shape(0.45, 0.3, 0.25),
    shape(0.8, 0.3, 0.2),
    shape(0.1, 0.2, 0.95),
    shape(0.45, 0.3, 0.95),
    shape(0.1, 0.2, 0.95),
    shape(-1.8, 0.1, 0.5),
    shape(0.1, 0.8, 0.2),
    shape(0.0, 0.025, 0.05),
    shape(0.1, 0.2, 0.6),
    shape(0.45, 0.3, 0.6),
    shape(0.1, 0.2, 0.7),
    shape(0.2, 0.2, -0.5),
    shape(0.45, 0.3, -0.5),
    shape(0.2, 0.2, 0.3),
    shape(0.45, 0.3, 0.3),
    shape(1.0, 0.5, 0.2),
    shape(0.125, 0.05, 1.2),
    shape(1.5, 0.025, 1.0),
    shape(0.1, 0.2, 2.0),
    shape(1.5, 0.025, 2.0),
    shape(1.5, 0.025, 2.0),
];

const CLASSIC: [Shape; 23] = [
    shape(-1.0, 0.4, 0.5),
    shape(0.1, 0.3, 0.8),
    shape(0.1, 0.2, 2.0),
    shape(0.3, 1.5, 0.2),
    shape(0.1, 0.3, 0.7),
    shape(0.1, 0.4, 0.05),
    shape(-0.2, 0.1, 0.8),
    shape(-0.5, 0.0, 0.5),
    shape(0.1, 0.3, 2.0),
    shape(0.1, 0.3, 0.5),
    shape(-1.0, 0.5, 0.0),
    shape(-0.5, 0.0, 0.0),
    shape(0.1, 0.3, 0.0),
    shape(0.3, 1.3, 0.0),
    shape(0.2, 1.0, 0.9),
    shape(-1.0, 0.1, 0.9),
    shape(0.0, 0.1, 0.8),
    shape(0.3, 0.8, 2.0),
    shape(0.3, 0.7, 0.7),
    shape(0.3, 0.8, 0.05),
    shape(0.2, 0.8, 0.2),
    shape(0.2, 0.4, 1.2),
    shape(1.8, 0.5, 1.2),
];

const RARE: [(u8, Shape); 21] = [
    (1, shape(0.125, 0.05, 0.8)),
    (2, shape(0.225, 0.25, 2.0)),
    (3, shape(1.0, 0.5, 0.2)),
    (4, shape(0.1, 0.4, 0.7)),
    (5, shape(0.3, 0.4, 0.25)),
    (6, shape(-0.1, 0.3, 0.8)),
    (12, shape(0.425, 0.45, 0.0)),
    (21, shape(0.2, 0.4, 0.95)),
    (23, shape(0.2, 0.4, 0.95)),
    (27, shape(0.2, 0.4, 0.6)),
    (28, shape(0.55, 0.5, 0.6)),
    (29, shape(0.2, 0.4, 0.7)),
    (30, shape(0.3, 0.4, -0.5)),
    (32, shape(0.2, 0.2, 0.25)),
    (33, shape(0.2, 0.2, 0.25)),
    (34, shape(1.0, 0.5, 0.2)),
    (35, shape(0.3625, 1.225, 1.1)),
    (36, shape(1.05, 1.2125, 1.0)),
    (37, shape(0.1, 0.2, 2.0)),
    (38, shape(0.45, 0.3, 2.0)),
    (39, shape(0.45, 0.3, 2.0)),
];

pub fn climate(biome: u8) -> (f32, f32) {
    let wetness = match biome & 127 {
        DESERT | HELL | DESERT_HILLS | SAVANNA..=MESA_PLATEAU => 0.0,
        EXTREME_HILLS | EXTREME_HILLS_EDGE | STONE_BEACH | COLD_BEACH | EXTREME_HILLS_WOODS => 0.3,
        PLAINS | BEACH | COLD_TAIGA | COLD_TAIGA_HILLS => 0.4,
        BIRCH_FOREST | BIRCH_HILLS => 0.6,
        FOREST | FOREST_HILLS | ROOFED_FOREST | TAIGA | TAIGA_HILLS => 0.8,
        MEGA_TAIGA | MEGA_TAIGA_HILLS | JUNGLE_EDGE => 0.8,
        SWAMP | JUNGLE | JUNGLE_HILLS => 0.9,
        MUSHROOM_ISLAND | MUSHROOM_SHORE => 1.0,
        _ => 0.5,
    };

    (shape_of(biome).warmth, wetness)
}

pub fn shape_of(biome: u8) -> &'static Shape {
    if rules().ground.classic {
        let own = rules().ground.own_shapes.iter().find(|(id, _)| *id == biome);
        return own.map(|(_, shape)| shape).or(CLASSIC.get(biome as usize)).unwrap_or(&CLASSIC[PLAINS as usize]);
    }

    let rare = RARE.iter().find(|(normal, _)| biome >= 128 && *normal == biome - 128);

    match rare {
        Some((_, shape)) => shape,
        None => COMMON.get(biome as usize).unwrap_or(&COMMON[PLAINS as usize]),
    }
}

pub fn rare_form(biome: u8) -> Option<u8> {
    RARE.iter().any(|(normal, _)| *normal == biome).then_some(biome | 128)
}

pub fn base(biome: u8) -> u8 {
    biome & 127
}

pub fn is_ocean(biome: u8) -> bool {
    matches!(biome, OCEAN | DEEP_OCEAN | FROZEN_OCEAN)
}

pub fn family(biome: u8) -> u8 {
    match base(biome) {
        BEACH | COLD_BEACH => BEACH,
        DESERT | DESERT_HILLS => DESERT,
        EXTREME_HILLS | EXTREME_HILLS_EDGE | EXTREME_HILLS_WOODS => EXTREME_HILLS,
        FOREST | FOREST_HILLS | BIRCH_FOREST | BIRCH_HILLS | ROOFED_FOREST => FOREST,
        ICE_PLAINS | ICE_MOUNTAINS => ICE_PLAINS,
        JUNGLE | JUNGLE_HILLS | JUNGLE_EDGE => JUNGLE,
        MESA | MESA_PLATEAU | MESA_PLATEAU_WOODS => MESA,
        MUSHROOM_ISLAND | MUSHROOM_SHORE => MUSHROOM_ISLAND,
        OCEAN | DEEP_OCEAN | FROZEN_OCEAN => OCEAN,
        RIVER | FROZEN_RIVER => RIVER,
        SAVANNA | SAVANNA_PLATEAU => SAVANNA,
        TAIGA | TAIGA_HILLS | COLD_TAIGA | COLD_TAIGA_HILLS | MEGA_TAIGA | MEGA_TAIGA_HILLS => TAIGA,
        other => other,
    }
}

pub fn similar(first: u8, second: u8) -> bool {
    let plateau = |biome: u8| matches!(biome, MESA_PLATEAU | MESA_PLATEAU_WOODS);
    if plateau(first) && first != second {
        return plateau(second);
    }

    family(first) == family(second)
}
