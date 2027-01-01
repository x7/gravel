use super::super::biome::*;
use super::super::features;
use super::super::trees::{Ground, TreeKind, big_oak_like_the_last, grow};
use super::{DANDELION, Decorator, FERN_GRASS, POPPY, TALL_GRASS};
use crate::data::blocks::{self, BlockState};
use crate::version::rules;

struct Garden {
    trees: Option<i32>,
    flowers: i32,
    grass: i32,
    dead_bushes: i32,
    cacti: i32,
}

const BARE: Garden = Garden {
    trees: None,
    flowers: 0,
    grass: 0,
    dead_bushes: 0,
    cacti: 0,
};

fn garden(biome: u8) -> Garden {
    match biome {
        FOREST => Garden {
            trees: Some(5),
            flowers: 2,
            grass: 2,
            ..BARE
        },
        RAINFOREST => Garden {
            trees: Some(5),
            grass: 10,
            ..BARE
        },
        SEASONAL_FOREST => Garden {
            trees: Some(2),
            flowers: 4,
            grass: 2,
            ..BARE
        },
        TAIGA => Garden {
            trees: Some(5),
            flowers: 2,
            grass: 1,
            ..BARE
        },
        DESERT => Garden {
            trees: Some(-20),
            dead_bushes: 2,
            cacti: 10,
            ..BARE
        },
        PLAINS => Garden {
            trees: Some(-20),
            flowers: 3,
            grass: 10,
            ..BARE
        },
        TUNDRA => Garden {
            trees: Some(-20),
            ..BARE
        },
        _ => BARE,
    }
}

impl Decorator<'_> {
    fn early_tree(&mut self) -> TreeKind {
        let rare = match self.biome {
            TAIGA => return [TreeKind::Spruce, TreeKind::Pine][(self.random.below(3) == 0) as usize],
            FOREST if self.random.below(5) == 0 => return TreeKind::Birch,
            FOREST | RAINFOREST => 3,
            _ => 10,
        };

        [TreeKind::Oak, TreeKind::BigOak][(self.random.below(rare) == 0) as usize]
    }

    fn early_woods(&mut self, count: i32) {
        for _ in 0..count {
            let (x, z) = self.spot();
            let kind = self.early_tree();
            grow(self.canvas, self.canvas.on_ground(x, z), kind, self.random);
        }
    }

    fn matching_woods(&mut self, count: i32) {
        let rare = self.random.below(10) == 0;
        let big = self.biome == RAINFOREST && self.random.below(3) == 0 || rare;
        let mut size = None;
        for _ in 0..count {
            let (x, z) = self.spot();
            let pos = self.canvas.on_ground(x, z);
            match big {
                true => big_oak_like_the_last(self.canvas, pos, &mut size, self.random),
                false => _ = grow(self.canvas, pos, TreeKind::Oak, self.random),
            }
        }
    }

    pub(super) fn early_plants(&mut self, woods: f64) {
        let garden = garden(self.biome);
        let dense = ((woods / 8.0 + self.random.double() * 4.0 + 4.0) / 3.0) as i32;
        let extra = (self.random.below(10) == 0) as i32;
        let trees = garden.trees.map_or(0, |trees| trees + dense) + extra;
        match rules().ground.woods_agree {
            true => self.matching_woods(trees),
            false => self.early_woods(trees),
        }

        for _ in 0..garden.flowers {
            let pos = self.anywhere();
            features::flowers(self.canvas, pos, DANDELION, self.random);
        }

        let wild = [0, 1][blocks::exists(blocks::TALL_GRASS) as usize];
        for _ in 0..garden.grass * wild {
            let fern = self.biome == RAINFOREST && self.random.below(3) != 0;
            let pos = self.anywhere();
            features::grass(self.canvas, pos, [TALL_GRASS, FERN_GRASS][fern as usize], self.random);
        }

        for _ in 0..garden.dead_bushes * wild {
            let pos = self.anywhere();
            features::grass(self.canvas, pos, BlockState::new(blocks::DEAD_BUSH, 0), self.random);
        }

        if self.random.below(2) == 0 {
            let pos = self.anywhere();
            features::flowers(self.canvas, pos, POPPY, self.random);
        }

        self.mushrooms(4, blocks::BROWN_MUSHROOM);
        self.mushrooms(8, blocks::RED_MUSHROOM);
        self.water_plants(0, garden.cacti);
        self.springs();
    }

    pub(super) fn clay(&mut self) {
        for _ in 0..10 {
            let (dx, y, dz) = (self.random.below(16), self.random.below(128), self.random.below(16));
            let start = self.canvas.corner.offset(dx, y, dz);
            if self.canvas.block(start).is_water() {
                let clay = BlockState::new(blocks::CLAY, 0);
                features::vein(self.canvas, start, clay, 33, blocks::SAND, self.random);
            }
        }
    }
}
