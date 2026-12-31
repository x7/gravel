use super::v1_2_5::{self, BOOK, PLANKS, SIGN, STAIRS, WOODEN_SLAB};
use super::v1_3_2::{BUTTON, MAP};
use super::v1_4_5::NETHER_BRICK_SLAB;
use super::v1_7_10::CRACKED_BRICKS;
use super::{Data, Olden, OwnRecipe, Rules, Version, Wild};
use crate::data::{blocks, items};
use crate::game::cats::Cats;

const LOG: i16 = blocks::LOG as i16;
pub const SANDSTONE: i16 = blocks::SANDSTONE as i16;

pub const RULES: Rules = Rules {
    olden: Olden {
        never_silked: &[blocks::ICE, blocks::GLASS_PANE, blocks::GLASS],
        furnaces_ignore_shift_clicks: true,
        saddles_fit_piglets: true,
        ..v1_2_5::RULES.olden
    },
    wild: Wild {
        cats: Cats::Restless,
        ..v1_2_5::RULES.wild
    },
    ..v1_2_5::RULES
};

pub const SAWN_LOG: OwnRecipe = OwnRecipe {
    width: 1,
    parts: &[LOG],
    result: (PLANKS, 4, 0),
};

pub const DATA: Data = Data {
    unknown_recipes: &[
        CRACKED_BRICKS,
        (blocks::STONE_BUTTON as i16, 0),
        (blocks::SNOW_LAYER as i16, 0),
        (blocks::STONE_SLAB as i16, NETHER_BRICK_SLAB),
        (items::GOLDEN_APPLE, 1),
        (items::BOOK, 0),
        (items::SIGN, 0),
        (PLANKS, 0),
        (PLANKS, 1),
        (PLANKS, 2),
        (PLANKS, 3),
        (SANDSTONE, 1),
        (SANDSTONE, 2),
    ],
    own_recipes: &[BUTTON, MAP, BOOK, SIGN, STAIRS, WOODEN_SLAB, SAWN_LOG],
    ..v1_2_5::DATA
};

pub static VERSION: Version = Version {
    name: "1.2.3",
    also: &["1.2", "1.2.1", "1.2.2"],
    protocol: 28,
    api: "1.2.3",
    wire: &v1_2_5::wire::Packets { tells_abilities: false },
    data: DATA,
    rules: RULES,
};
