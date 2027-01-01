pub mod incoming;
pub mod wire;

use super::v1_4_5::NETHER_BRICK_SLAB;
use super::v1_6_4::axes_cut_slabs;
use super::v1_7_10::CRACKED_BRICKS;
use super::{Data, Gear, Ground, Handling, Missing, Olden, OwnRecipe, Rare, Rules, Version, Wild, v1_4_2};
use crate::data::items::{COMPASS, PAPER, ToolKind};
use crate::data::{blocks, effects, items};
use crate::game::herds::{Fauna, herd};
use crate::game::mob::MobKind;
use crate::game::trading::Deal::*;

pub const RULES: Rules = Rules {
    olden: Olden {
        fires_ignore_difficulty: true,
        ..v1_4_2::RULES.olden
    },
    missing_commands: Missing {
        names: &["clear", "difficulty", "gamerule", "spawnpoint", "weather"],
        newer: Some(&v1_4_2::RULES.missing_commands),
    },
    last_effect: effects::POISON,
    missing_mobs: &[
        MobKind::Rabbit,
        MobKind::Endermite,
        MobKind::Guardian,
        MobKind::Horse,
        MobKind::Bat,
        MobKind::Witch,
        MobKind::Wither,
    ],
    hooks_turned_around: true,
    one_clock: true,
    whole_spot_shift: [0.0, 0.0],
    repriced: &[
        Buys(PAPER, 19, 29),
        Buys(items::BOOK, 12, 14),
        Bundles(items::ARROW, 5, 5),
        Swaps(blocks::GRAVEL as i16, 10, items::FLINT, 2, 3),
    ],
    handling: Handling {
        punches_flip_switches: true,
        spawn_reach: |_| 10,
        breeding_and_fishing_teach: false,
        trapdoors_hang_high: false,
        logs_follow_eyes: true,
        repeaters_lock: false,
        repair_bonus: Some(10),
        leather_takes_dye: false,
        compass_draws_map: true,
        map_middle: |spot, _| spot.floor() as i32,
        ..v1_4_2::RULES.handling
    },
    wild: Wild {
        saddles_drop: false,
        gear: Gear::Bare,
        own_footsteps: false,
        armed_mobs_swing: &[],
        bites: &[(MobKind::Wolf, 2.0), (MobKind::Zombie, 4.0), (MobKind::PigZombie, 1.0)],
        endermen_gasp: false,
        fauna: Fauna {
            fortress: &[
                herd(MobKind::Blaze, 10, [2, 3]),
                herd(MobKind::PigZombie, 10, [4, 4]),
                herd(MobKind::MagmaCube, 3, [4, 4]),
            ],
            slimes_like_swamps: false,
            ..v1_4_2::RULES.wild.fauna
        },
        tiny_slimes_hop_quietly: true,
        wolves_wear_collars: false,
        zombies_infect: false,
        pig_food: &[items::WHEAT],
        chicken_food: &[items::WHEAT],
        rare: &[
            Rare {
                mob: MobKind::Zombie,
                items: &[
                    items::IRON_SWORD,
                    items::IRON_HELMET,
                    items::IRON_INGOT,
                    items::IRON_SHOVEL,
                ],
                may_glow: false,
            },
            Rare {
                mob: MobKind::PigZombie,
                items: &[items::GOLDEN_SWORD, items::GOLDEN_HELMET, items::GOLD_INGOT],
                may_glow: true,
            },
            Rare {
                mob: MobKind::Skeleton,
                items: &[items::BOW],
                may_glow: true,
            },
        ],
        ..v1_4_2::RULES.wild
    },
    ground: Ground {
        silverfish_veins: 0,
        farms_mix_crops: false,
        starts_mine: |random| random.below(100) == 0,
        ..v1_4_2::RULES.ground
    },
    ..v1_4_2::RULES
};

pub const BUTTON: OwnRecipe = OwnRecipe {
    width: 1,
    parts: &[blocks::STONE as i16; 2],
    result: (blocks::STONE_BUTTON as i16, 1, 0),
};

pub const MAP: OwnRecipe = OwnRecipe {
    width: 3,
    parts: &[PAPER, PAPER, PAPER, PAPER, COMPASS, PAPER, PAPER, PAPER, PAPER],
    result: (items::FILLED_MAP, 1, 0),
};

pub const STRONG_STEW: (i16, i32, f32) = (items::MUSHROOM_STEW, 8, 9.6);

pub fn swords_cut_all(kind: ToolKind, block: u16, speed: f32) -> Option<f32> {
    match (kind, block) {
        (ToolKind::Sword, blocks::WEB) => None,
        (ToolKind::Sword, _) => Some(1.5),
        (ToolKind::Axe, blocks::VINE | blocks::COCOA) => Some(1.0),
        _ => axes_cut_slabs(kind, block, speed),
    }
}

pub const DATA: Data = Data {
    unknown_ids: &[137..=199, 389..=1000, 2267..=2267],
    unknown_recipes: &[
        CRACKED_BRICKS,
        (blocks::STONE_BUTTON as i16, 0),
        (blocks::SNOW_LAYER as i16, 0),
        (blocks::STONE_SLAB as i16, NETHER_BRICK_SLAB),
    ],
    own_recipes: &[BUTTON, MAP],
    never_stacked: &[items::WRITTEN_BOOK, items::FILLED_MAP],
    own_foods: &[STRONG_STEW],
    own_speeds: swords_cut_all,
    ..v1_4_2::DATA
};

pub static VERSION: Version = Version {
    name: "1.3.2",
    also: &["1.3", "1.3.1"],
    protocol: 39,
    api: "1.3.2",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
