mod early;

use super::biome::{self, *};
use super::canvas::Canvas;
use super::features;
use super::surface::GRASS_NOISE;
use super::trees::{self, TreeKind, grow};
use crate::data::blocks::{self, BlockState};
use crate::data::items;
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::position::BlockPos;

const FERN: u8 = 3;
const DAISY: BlockState = BlockState::new(blocks::RED_FLOWER, 8);
const DANDELION: BlockState = BlockState::new(blocks::YELLOW_FLOWER, 0);
const POPPY: BlockState = BlockState::new(blocks::RED_FLOWER, 0);
const TALL_GRASS: BlockState = BlockState::new(blocks::TALL_GRASS, 1);
const FERN_GRASS: BlockState = BlockState::new(blocks::TALL_GRASS, 2);

#[derive(Clone, Copy)]
struct Recipe {
    trees: i32,
    flowers: i32,
    grass: i32,
    dead_bushes: i32,
    lilies: i32,
    mushrooms: i32,
    reeds: i32,
    cacti: i32,
    giant_mushrooms: i32,
    sand: i32,
    gravel: i32,
}

const USUAL: Recipe = Recipe {
    trees: 0,
    flowers: 2,
    grass: 1,
    dead_bushes: 0,
    lilies: 0,
    mushrooms: 0,
    reeds: 0,
    cacti: 0,
    giant_mushrooms: 0,
    sand: 3,
    gravel: 1,
};

fn classic_recipe(biome: u8) -> Recipe {
    match biome {
        PLAINS | DESERT | DESERT_HILLS | FOREST | FOREST_HILLS | MUSHROOM_ISLAND | MUSHROOM_SHORE | BEACH => {
            recipe(biome)
        }
        JUNGLE | JUNGLE_HILLS => recipe(biome),
        TAIGA | TAIGA_HILLS => Recipe { trees: 10, ..USUAL },
        SWAMP => Recipe {
            flowers: -999,
            grass: 1,
            lilies: [0, 4][items::exists(blocks::WATERLILY as i16) as usize],
            sand: 3,
            gravel: 1,
            ..recipe(biome)
        },
        _ => USUAL,
    }
}

fn classic_tree(biome: u8, random: &mut JavaRandom) -> TreeKind {
    match biome {
        FOREST | FOREST_HILLS if random.below(5) == 0 => TreeKind::Birch,
        TAIGA | TAIGA_HILLS | SWAMP | JUNGLE | JUNGLE_HILLS => tree(biome, random),
        _ => [TreeKind::Oak, TreeKind::BigOak][(random.below(10) == 0) as usize],
    }
}

fn recipe(biome: u8) -> Recipe {
    let sparse = Recipe { trees: -999, ..USUAL };
    match biome {
        FLOWER_FOREST => Recipe {
            trees: 6,
            flowers: 100,
            ..USUAL
        },
        163 | 164 => Recipe {
            trees: 2,
            grass: 5,
            ..USUAL
        },
        _ => match biome::base(biome) {
            PLAINS => Recipe {
                flowers: 4,
                grass: 10,
                ..sparse
            },
            DESERT | DESERT_HILLS => Recipe {
                dead_bushes: 2,
                reeds: 50,
                cacti: 10,
                ..sparse
            },
            ROOFED_FOREST => Recipe { grass: 2, ..sparse },
            FOREST | FOREST_HILLS | BIRCH_FOREST | BIRCH_HILLS => Recipe {
                trees: 10,
                grass: 2,
                ..USUAL
            },
            TAIGA | TAIGA_HILLS | COLD_TAIGA | COLD_TAIGA_HILLS => Recipe {
                trees: 10,
                mushrooms: 1,
                ..USUAL
            },
            MEGA_TAIGA | MEGA_TAIGA_HILLS => Recipe {
                trees: 10,
                grass: 7,
                dead_bushes: 1,
                mushrooms: 3,
                ..USUAL
            },
            SWAMP => Recipe {
                trees: 2,
                flowers: 1,
                grass: 5,
                dead_bushes: 1,
                lilies: 4,
                mushrooms: 8,
                reeds: 10,
                sand: 0,
                gravel: 0,
                ..USUAL
            },
            MUSHROOM_ISLAND | MUSHROOM_SHORE => Recipe {
                trees: -100,
                flowers: -100,
                grass: -100,
                mushrooms: 1,
                giant_mushrooms: 1,
                ..USUAL
            },
            BEACH | COLD_BEACH | STONE_BEACH => sparse,
            JUNGLE | JUNGLE_HILLS => Recipe {
                trees: 50,
                flowers: 4,
                grass: 25,
                ..USUAL
            },
            JUNGLE_EDGE => Recipe {
                trees: 2,
                flowers: 4,
                grass: 25,
                ..USUAL
            },
            SAVANNA | SAVANNA_PLATEAU => Recipe {
                trees: 1,
                flowers: 4,
                grass: 20,
                ..USUAL
            },
            EXTREME_HILLS_EDGE | EXTREME_HILLS_WOODS if biome < 128 => Recipe { trees: 3, ..USUAL },
            MESA | MESA_PLATEAU | MESA_PLATEAU_WOODS => Recipe {
                trees: [-999, 5][(biome::base(biome) == MESA_PLATEAU_WOODS) as usize],
                flowers: 0,
                dead_bushes: 20,
                reeds: 3,
                cacti: 5,
                ..USUAL
            },
            _ => USUAL,
        },
    }
}

fn tree(biome: u8, random: &mut JavaRandom) -> TreeKind {
    let mut roll = |limit: i32| random.below(limit);
    match biome {
        155 | 156 if roll(2) != 0 => TreeKind::TallBirch,
        155 | 156 => TreeKind::Birch,
        160 | 161 if roll(3) == 0 => TreeKind::GiantSpruce,
        _ => match biome::base(biome) {
            EXTREME_HILLS | EXTREME_HILLS_EDGE | EXTREME_HILLS_WOODS if roll(3) > 0 => TreeKind::Spruce,
            ICE_PLAINS | ICE_MOUNTAINS => TreeKind::Spruce,
            ROOFED_FOREST if roll(3) > 0 => TreeKind::DarkOak,
            FOREST | FOREST_HILLS | ROOFED_FOREST if roll(5) != 0 => TreeKind::Oak,
            FOREST | FOREST_HILLS | ROOFED_FOREST | BIRCH_FOREST | BIRCH_HILLS => TreeKind::Birch,
            MEGA_TAIGA | MEGA_TAIGA_HILLS if biome < 128 && roll(3) == 0 => {
                [TreeKind::GiantPine, TreeKind::GiantSpruce][(roll(13) == 0) as usize]
            }
            TAIGA | TAIGA_HILLS | COLD_TAIGA | COLD_TAIGA_HILLS | MEGA_TAIGA | MEGA_TAIGA_HILLS => {
                [TreeKind::Spruce, TreeKind::Pine][(roll(3) == 0) as usize]
            }
            SWAMP => TreeKind::Swamp,
            JUNGLE | JUNGLE_HILLS | JUNGLE_EDGE => jungle_tree(biome::base(biome) == JUNGLE_EDGE, random),
            SAVANNA | SAVANNA_PLATEAU if roll(5) > 0 => TreeKind::Acacia,
            SAVANNA | SAVANNA_PLATEAU | MESA | MESA_PLATEAU | MESA_PLATEAU_WOODS => TreeKind::Oak,
            _ => [TreeKind::Oak, TreeKind::BigOak][(roll(10) == 0) as usize],
        },
    }
}

fn jungle_tree(edge: bool, random: &mut JavaRandom) -> TreeKind {
    if random.below(10) == 0 {
        return TreeKind::BigOak;
    }

    if random.below(2) == 0 {
        return TreeKind::Shrub;
    }

    [TreeKind::VinedJungle, TreeKind::GiantJungle][(!edge && random.below(3) == 0) as usize]
}

fn flower(biome: u8, pos: BlockPos, random: &mut JavaRandom) -> BlockState {
    let red = |meta: u8| BlockState::new(blocks::RED_FLOWER, meta);
    match biome {
        SWAMP => red(1),
        FLOWER_FOREST => {
            let noise = GRASS_NOISE.at(pos.x as f64 / 48.0, pos.z as f64 / 48.0);
            let kinds = rules().ground.forest_flowers;
            kinds[(((1.0 + noise) / 2.0).clamp(0.0, 0.9999) * kinds.len() as f64) as usize]
        }
        PLAINS | SUNFLOWER_PLAINS => {
            if GRASS_NOISE.at(pos.x as f64 / 200.0, pos.z as f64 / 200.0) < -0.8 {
                return red(rules().ground.tulips[random.below(4) as usize]);
            }

            if random.below(3) == 0 {
                return DANDELION;
            }

            [POPPY, red(3), DAISY][random.below(3) as usize]
        }
        _ => [POPPY, DANDELION][(random.below(3) > 0) as usize],
    }
}

struct Decorator<'a> {
    canvas: &'a mut Canvas,
    random: &'a mut JavaRandom,
    biome: u8,
    seed: i64,
    classic: bool,
}

pub fn decorate(canvas: &mut Canvas, biome: u8, seed: i64, random: &mut JavaRandom) {
    let classic = rules().ground.classic;
    let mut recipe = [recipe, classic_recipe][classic as usize](biome);
    let mut decorator = Decorator {
        canvas,
        random,
        biome,
        seed,
        classic,
    };
    decorator.before(&mut recipe);
    decorator.ores();
    decorator.plants(&recipe);
    decorator.after();
}

pub fn decorate_early(canvas: &mut Canvas, biome: u8, woods: f64, random: &mut JavaRandom) {
    let mut decorator = Decorator {
        canvas,
        random,
        biome,
        seed: 0,
        classic: true,
    };
    decorator.clay();
    decorator.ores();
    decorator.early_plants(woods);
}

impl Decorator<'_> {
    fn spot(&mut self) -> (i32, i32) {
        let x = self.canvas.corner.x + self.random.below(16) + 8;

        (x, self.canvas.corner.z + self.random.below(16) + 8)
    }

    fn tree(&mut self) -> TreeKind {
        match [tree, classic_tree][self.classic as usize](self.biome, self.random) {
            TreeKind::BigOak if rules().ground.big_oaks_share_size => {
                let size = trees::big_oak_size(&mut JavaRandom::new(self.seed + self.biome as i64));
                TreeKind::SizedOak(size)
            }
            kind => kind,
        }
    }

    fn ground(&mut self) -> BlockPos {
        let (x, z) = self.spot();

        self.canvas.on_ground(x, z)
    }

    fn anywhere(&mut self) -> BlockPos {
        let (dx, y) = (self.random.below(16) + 8, self.random.below(rules().ground.ceiling));

        self.canvas.corner.offset(dx, y, self.random.below(16) + 8)
    }

    fn column(&mut self) -> Option<BlockPos> {
        if !self.classic {
            return self.wherever();
        }

        let (x, z) = self.spot();

        Some(BlockPos::new(x, self.random.below(rules().ground.ceiling), z))
    }

    fn somewhere(&mut self, stretch: impl Fn(i32) -> i32) -> Option<BlockPos> {
        if self.classic {
            return Some(self.anywhere());
        }

        let top = self.ground();
        let limit = stretch(top.y);

        (limit > 0).then(|| BlockPos::new(top.x, self.random.below(limit), top.z))
    }

    fn ores(&mut self) {
        for (block, size, count, top) in rules().ground.veins {
            for _ in 0..*count {
                let (dx, dy, dz) = (self.random.below(16), self.random.below(*top), self.random.below(16));
                features::vein(
                    self.canvas,
                    self.canvas.corner.offset(dx, dy, dz),
                    *block,
                    *size,
                    blocks::STONE,
                    self.random,
                );
            }
        }

        if !blocks::exists(blocks::LAPIS_ORE) {
            return;
        }

        let dx = self.random.below(16);
        let y = self.random.below(16) + self.random.below(16);
        let start = self.canvas.corner.offset(dx, y, self.random.below(16));
        features::vein(self.canvas, start, BlockState::new(blocks::LAPIS_ORE, 0), 7, blocks::STONE, self.random);
    }

    fn shores(&mut self, count: i32, block: u16, size: i32) {
        for _ in 0..count {
            let (x, z) = self.spot();
            let floor = self.canvas.on_floor(x, z);
            features::shore(self.canvas, floor, BlockState::new(block, 0), size, self.random);
        }
    }

    fn plants(&mut self, recipe: &Recipe) {
        self.shores(recipe.sand, blocks::SAND, 7);
        self.shores(1, blocks::CLAY, 4);
        match self.classic {
            true => self.shores(recipe.gravel, blocks::SAND, 7),
            false => self.shores(recipe.gravel, blocks::GRAVEL, 6),
        }

        let extra = (self.random.below(10) == 0) as i32;
        for _ in 0..recipe.trees + extra {
            let (x, z) = self.spot();
            let kind = self.tree();
            grow(self.canvas, self.canvas.on_ground(x, z), kind, self.random);
        }

        for _ in 0..recipe.giant_mushrooms {
            let pos = self.ground();
            self.giant_mushroom(pos);
        }

        for _ in 0..[0, recipe.flowers][self.classic as usize] {
            self.classic_flowers();
        }

        for _ in 0..[recipe.flowers, 0][self.classic as usize] {
            if let Some(pos) = self.somewhere(|top| top + 32) {
                let flower = flower(self.biome, pos, self.random);
                features::flowers(self.canvas, pos, flower, self.random);
            }
        }

        self.cover(recipe);
        self.water_plants(recipe.reeds, recipe.cacti);
        self.springs();
    }

    fn springs(&mut self) {
        for _ in 0..50 {
            self.spring(blocks::FLOWING_WATER);
        }

        for _ in 0..20 {
            self.spring(blocks::FLOWING_LAVA);
        }
    }

    fn classic_flowers(&mut self) {
        let pos = self.anywhere();
        features::flowers(self.canvas, pos, DANDELION, self.random);
        if self.random.below(4) == 0 {
            let pos = self.anywhere();
            features::flowers(self.canvas, pos, rules().ground.second_flower, self.random);
        }
    }

    fn wherever(&mut self) -> Option<BlockPos> {
        self.somewhere(|top| top * 2)
    }

    fn cover(&mut self, recipe: &Recipe) {
        for _ in 0..recipe.grass {
            if let Some(pos) = self.wherever() {
                let fern = self.wants_fern();
                features::grass(self.canvas, pos, [TALL_GRASS, FERN_GRASS][fern as usize], self.random);
            }
        }

        for _ in 0..recipe.dead_bushes {
            if let Some(pos) = self.wherever() {
                features::grass(self.canvas, pos, BlockState::new(blocks::DEAD_BUSH, 0), self.random);
            }
        }

        for _ in 0..recipe.lilies {
            if let Some(pos) = self.column() {
                features::lilies(self.canvas, pos, self.random);
            }
        }

        for _ in 0..recipe.mushrooms {
            if self.random.below(4) == 0 {
                let pos = self.ground();
                features::mushrooms(self.canvas, pos, blocks::BROWN_MUSHROOM, self.random);
            }

            if self.random.below(8) == 0
                && let Some(pos) = self.column()
            {
                features::mushrooms(self.canvas, pos, blocks::RED_MUSHROOM, self.random);
            }
        }

        self.mushrooms(4, blocks::BROWN_MUSHROOM);
        self.mushrooms(8, blocks::RED_MUSHROOM);
    }

    fn mushrooms(&mut self, chance: i32, mushroom: u16) {
        if self.random.below(chance) != 0 {
            return;
        }

        if let Some(pos) = self.wherever() {
            features::mushrooms(self.canvas, pos, mushroom, self.random);
        }
    }

    fn water_plants(&mut self, reeds: i32, cacti: i32) {
        for idx in 0..reeds + 10 {
            let place = [Self::wherever, Self::column][(idx < reeds) as usize](self);
            if let Some(pos) = place {
                features::reeds(self.canvas, pos, self.random);
            }
        }

        if self.random.below(32) == 0
            && let Some(pos) = self.wherever()
        {
            features::pumpkins(self.canvas, pos, self.random);
        }

        for _ in 0..cacti {
            if let Some(pos) = self.wherever() {
                features::cacti(self.canvas, pos, self.random);
            }
        }
    }

    fn spring(&mut self, liquid: u16) {
        let dx = self.random.below(16) + 8;
        let ceiling = rules().ground.ceiling;
        let limit = match liquid {
            blocks::FLOWING_WATER => self.random.below(ceiling - 8) + 8,
            _ => {
                let limit = self.random.below(ceiling - 16) + 8;
                self.random.below(limit) + 8
            }
        };
        let y = self.random.below(limit);
        let pos = self.canvas.corner.offset(dx, y, self.random.below(16) + 8);
        features::spring(self.canvas, pos, liquid, blocks::STONE);
    }

    fn wants_fern(&mut self) -> bool {
        match biome::family(self.biome) {
            TAIGA if !self.classic => self.random.below(5) > 0,
            JUNGLE => self.random.below(4) == 0,
            _ => false,
        }
    }

    fn giant_mushroom(&mut self, pos: BlockPos) {
        let brown = self.random.bool() != self.classic;
        let kind = [TreeKind::RedMushroom, TreeKind::BrownMushroom][brown as usize];
        grow(self.canvas, pos, kind, self.random);
    }

    fn tall_plants(&mut self, count: i32, kind: u8) {
        for _ in 0..count {
            if let Some(pos) = self.somewhere(|top| top + 32) {
                features::tall_plants(self.canvas, pos, kind, self.random);
            }
        }
    }

    fn before(&mut self, recipe: &mut Recipe) {
        let corner = self.canvas.corner;
        match self.biome {
            _ if self.classic => {}
            PLAINS | SUNFLOWER_PLAINS => {
                let noise = GRASS_NOISE.at((corner.x + 8) as f64 / 200.0, (corner.z + 8) as f64 / 200.0);
                if noise < -0.8 {
                    (recipe.flowers, recipe.grass) = (15, 5);
                }

                self.tall_plants([7, 0][(noise < -0.8) as usize], 2);
                self.tall_plants([0, 10][(self.biome == SUNFLOWER_PLAINS) as usize], 0);
            }
            FOREST | FOREST_HILLS | BIRCH_FOREST | BIRCH_HILLS | FLOWER_FOREST | ROOFED_FOREST | 157 => {
                self.forest_floor();
            }
            TAIGA | TAIGA_HILLS | COLD_TAIGA | COLD_TAIGA_HILLS => self.tall_plants(7, FERN),
            MEGA_TAIGA | MEGA_TAIGA_HILLS | 160 | 161 => {
                for _ in 0..self.random.below(3) {
                    let pos = self.ground();
                    features::boulder(self.canvas, pos, self.random);
                }

                self.tall_plants(7, FERN);
            }
            SAVANNA | SAVANNA_PLATEAU => self.tall_plants(7, 2),
            ICE_SPIKES => {
                for _ in 0..3 {
                    let pos = self.ground();
                    features::ice_spike(self.canvas, pos, self.random);
                }

                for _ in 0..2 {
                    let pos = self.ground();
                    features::ice_path(self.canvas, pos, self.random);
                }
            }
            _ => {}
        }
    }

    fn forest_floor(&mut self) {
        let corner = self.canvas.corner;
        let roofed = biome::base(self.biome) == ROOFED_FOREST;
        for idx in (0..16).filter(|_| roofed) {
            let x = corner.x + idx / 4 * 4 + 9 + self.random.below(3);
            let z = corner.z + idx % 4 * 4 + 9 + self.random.below(3);
            let pos = self.canvas.on_ground(x, z);
            if self.random.below(20) == 0 {
                self.giant_mushroom(pos);
                continue;
            }

            let kind = self.tree();
            grow(self.canvas, pos, kind, self.random);
        }

        let patches = self.random.below(5) - 3 + [0, 2][(self.biome == FLOWER_FOREST) as usize];
        for _ in 0..patches {
            let kind = [1, 4, 5][self.random.below(3) as usize];
            for _ in 0..5 {
                let pos = self.somewhere(|top| top + 32);
                if pos.is_some_and(|pos| features::tall_plants(self.canvas, pos, kind, self.random)) {
                    break;
                }
            }
        }
    }

    fn after(&mut self) {
        match self.biome {
            DESERT | DESERT_HILLS if rules().ground.wells && self.random.below(1000) == 0 => {
                let pos = self.ground();
                features::desert_well(self.canvas, pos.up());
            }
            EXTREME_HILLS | EXTREME_HILLS_EDGE | EXTREME_HILLS_WOODS | 131 | 162 => self.mountain_ores(),
            JUNGLE | JUNGLE_HILLS if self.classic => {
                for _ in 0..50 {
                    let (x, z) = self.spot();
                    features::vines(self.canvas, BlockPos::new(x, 64, z), self.random);
                }
            }
            JUNGLE | JUNGLE_HILLS | JUNGLE_EDGE => {
                if let Some(pos) = self.wherever() {
                    features::melons(self.canvas, pos, self.random);
                }
            }
            _ => {}
        }
    }

    fn mountain_ores(&mut self) {
        let corner = self.canvas.corner;
        let gems = match rules().ground.emeralds {
            true => 3 + self.random.below(6),
            false => 0,
        };
        for _ in 0..gems {
            let (dx, y, dz) = (self.random.below(16), self.random.below(28) + 4, self.random.below(16));
            let emerald = BlockState::new(blocks::EMERALD_ORE, 0);
            self.canvas.replace(corner.offset(dx, y, dz), blocks::STONE, emerald);
        }

        for _ in 0..rules().ground.silverfish_veins {
            let (dx, y, dz) = (self.random.below(16), self.random.below(64), self.random.below(16));
            let eggs = BlockState::new(blocks::MONSTER_EGG, 0);
            features::vein(self.canvas, corner.offset(dx, y, dz), eggs, 9, blocks::STONE, self.random);
        }
    }
}
