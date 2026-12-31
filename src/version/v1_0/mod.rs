pub mod incoming;
pub mod wire;

use super::v1_2_5::STALE_COOKIE;
use super::v1_3_2::STRONG_STEW;
use super::{Data, Ground, Olden, OwnBoxes, OwnRecipe, Rooms, Rules, Version, Wild, v1_1, with};
use crate::data::{blocks, effects, items};
use crate::game::combat::enchant;
use crate::game::fight::Fight;
use crate::world::generator::biome::{self, shape};

const GOLD: i16 = blocks::GOLD_BLOCK as i16;

pub const RULES: Rules = Rules {
    ground: Ground {
        own_shapes: &[
            (biome::EXTREME_HILLS, shape(0.2, 1.8, 0.2)),
            (biome::ICE_MOUNTAINS, shape(0.2, 1.8, 0.0)),
            (biome::TAIGA, shape(0.1, 0.4, 0.3)),
        ],
        hills_and_beaches: false,
        homes: &[biome::FOREST, biome::SWAMP, biome::TAIGA],
        ..v1_1::RULES.ground
    },
    rooms: Rooms {
        smithy_chests: false,
        lowest_house: 63,
        ..v1_1::RULES.rooms
    },
    olden: Olden {
        steps_trample_crops: true,
        gates_ignore_redstone: true,
        new_rails_stay_unpowered: true,
        stems_need_farmland: true,
        oaks_bear_no_apples: true,
        arrows_never_ignite: true,
        lucky_enchanting: true,
        brewing_ticks: 600,
        ..v1_1::RULES.olden
    },
    wild: Wild {
        sheep_never_graze: true,
        fleece: [2, 4],
        magma_cubes_keep_cream: true,
        creeper_records: 2,
        ..v1_1::RULES.wild
    },
    fight: Fight {
        golden_apple: &[(effects::REGENERATION, 0, 600)],
        ..v1_1::RULES.fight
    },
    ..v1_1::RULES
};

const SHUT: &[[f64; 6]] = &[[0.0, 0.0, 0.0, 1.0, 1.5, 1.0]];
const GATE: OwnBoxes = (blocks::FENCE_GATE, &[SHUT, SHUT, SHUT, SHUT, &[], &[], &[], &[]]);
const LADDER: OwnBoxes = (
    blocks::LADDER,
    &[
        &[],
        &[],
        &[[0.0, 0.0, 0.875, 1.0, 1.0, 1.0]],
        &[[0.0, 0.0, 0.0, 1.0, 1.0, 0.125]],
        &[[0.875, 0.0, 0.0, 1.0, 1.0, 1.0]],
        &[[0.0, 0.0, 0.0, 0.125, 1.0, 1.0]],
    ],
);

const GOLDEN_APPLE: OwnRecipe = OwnRecipe {
    width: 3,
    parts: &[GOLD, GOLD, GOLD, GOLD, items::APPLE, GOLD, GOLD, GOLD, GOLD],
    result: (items::GOLDEN_APPLE, 1, 0),
};

pub const DATA: Data = Data {
    unknown_ids: &[123..=199, 383..=1000, 2267..=2267],
    own_recipes: &with::<_, 14>(v1_1::DATA.own_recipes, &[GOLDEN_APPLE]),
    unknown_recipes: &with::<_, 20>(v1_1::DATA.unknown_recipes, &[(items::GOLDEN_APPLE, 0)]),
    unknown_enchantments: &[enchant::POWER, enchant::PUNCH, enchant::FLAME, enchant::INFINITY],
    own_boxes: &with::<_, 9>(v1_1::DATA.own_boxes, &[GATE, LADDER]),
    own_foods: &[STRONG_STEW, STALE_COOKIE, (items::GOLDEN_APPLE, 10, 24.0)],
    ..v1_1::DATA
};

pub static VERSION: Version = Version {
    name: "1.0",
    also: &["1.0.0", "1.0.1"],
    protocol: 22,
    api: "1.0",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
