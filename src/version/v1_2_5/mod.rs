pub mod incoming;
pub mod wire;

use super::v1_3_2::{self, BUTTON, MAP, STRONG_STEW};
use super::v1_4_5::NETHER_BRICK_SLAB;
use super::v1_7_10::CRACKED_BRICKS;
use super::{Data, Ground, Olden, OwnRecipe, Rules, Version, Wild};
use crate::data::items::PAPER;
use crate::data::{blocks, items};
use crate::world::generator::biome::{self, shape};

pub const PLANKS: i16 = blocks::PLANKS as i16;
const WOODEN_STONE_SLAB: i16 = 2;
const ENCHANTED: i16 = 1;

fn level_cost(level: i32) -> i32 {
    7 + ((level * 7) >> 1)
}

pub const RULES: Rules = Rules {
    level_cost,
    ground: Ground {
        own_shapes: &[
            (biome::EXTREME_HILLS, shape(0.2, 1.3, 0.2)),
            (biome::ICE_MOUNTAINS, shape(0.2, 1.2, 0.0)),
            (biome::DESERT_HILLS, shape(0.2, 0.7, 2.0)),
            (biome::FOREST_HILLS, shape(0.2, 0.6, 0.7)),
            (biome::TAIGA_HILLS, shape(0.2, 0.7, 0.05)),
            (biome::JUNGLE_HILLS, shape(1.8, 0.2, 1.2)),
        ],
        temples: false,
        sandstone_towns: false,
        emeralds: false,
        cocoa: false,
        ..v1_3_2::RULES.ground
    },
    olden: Olden {
        whispers_are_plain: true,
        never_silked: &[blocks::ICE, blocks::GLASS_PANE],
        silk_halves_slabs: true,
        instant_blocks_wear_tools: true,
        only_mobs_hold_experience: true,
        dispensers_only_throw: true,
        boats_break_apart: true,
        vehicles_take_every_hit: true,
        items_lie_apart: true,
        arrows_miss_plates: true,
        warts_need_the_nether: true,
        ice_survives_the_nether: true,
        eggs_hatch_plain: true,
        blasts_ignore_difficulty: true,
        blasts_push_weakly: true,
        cauldrons_ignore_rain: true,
        logs_always_stand: true,
        flipped_tops_hold_nothing: true,
        plates_need_wooden_fences: true,
        lava_burns_the_bucket: true,
        wooden_tools_never_burn: true,
        harsh_enchanting: true,
        shift_clicks_only_smelt: true,
        furnaces_ignore_shift_clicks: false,
        saddles_fit_piglets: false,
        villagers_never_trade: true,
        no_adventures: true,
        creative_players_get_chased: true,
        levers_never_hang: true,
        plain_blocks: &[blocks::MONSTER_EGG],
        ..v1_3_2::RULES.olden
    },
    wild: Wild {
        pork: [0, 2],
        pigmen_leave_portals: false,
        ..v1_3_2::RULES.wild
    },
    ..v1_3_2::RULES
};

pub const STALE_COOKIE: (i16, i32, f32) = (items::COOKIE, 1, 0.2);

pub const BOOK: OwnRecipe = OwnRecipe {
    width: 1,
    parts: &[PAPER; 3],
    result: (items::BOOK, 1, 0),
};

pub const SIGN: OwnRecipe = OwnRecipe {
    width: 3,
    parts: &[PLANKS, PLANKS, PLANKS, PLANKS, PLANKS, PLANKS, 0, items::STICK, 0],
    result: (items::SIGN, 1, 0),
};

pub const STAIRS: OwnRecipe = OwnRecipe {
    width: 3,
    parts: &[PLANKS, 0, 0, PLANKS, PLANKS, 0, PLANKS, PLANKS, PLANKS],
    result: (blocks::OAK_STAIRS as i16, 4, 0),
};

pub const WOODEN_SLAB: OwnRecipe = OwnRecipe {
    width: 3,
    parts: &[PLANKS; 3],
    result: (blocks::STONE_SLAB as i16, 6, WOODEN_STONE_SLAB),
};

pub const DATA: Data = Data {
    own_titles: &[("container.chestDouble", "Large chest")],
    unknown_ids: &[125..=199, 386..=1000, 2267..=2267],
    unknown_recipes: &[
        CRACKED_BRICKS,
        (blocks::STONE_BUTTON as i16, 0),
        (blocks::SNOW_LAYER as i16, 0),
        (blocks::STONE_SLAB as i16, NETHER_BRICK_SLAB),
        (items::GOLDEN_APPLE, ENCHANTED),
        (items::BOOK, 0),
        (items::SIGN, 0),
    ],
    own_recipes: &[BUTTON, MAP, BOOK, SIGN, STAIRS, WOODEN_SLAB],
    enchantments: include_str!("../../../data/1.2.5/enchantments.json"),
    own_foods: &[STRONG_STEW, STALE_COOKIE],
    never_stacked: &[items::FILLED_MAP, items::SIGN, items::BUCKET],
    ..v1_3_2::DATA
};

pub static VERSION: Version = Version {
    name: "1.2.5",
    also: &["1.2.4"],
    protocol: 29,
    api: "1.2.5",
    wire: &wire::Packets { tells_abilities: true },
    data: DATA,
    rules: RULES,
};
