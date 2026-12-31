use super::v1_7_10::CRACKED_BRICKS;
use super::{Data, Gear, GearOdds, Handling, Rules, Version, Wild, v1_4_7};
use crate::data::{blocks, items};
use crate::game::combat::enchant;
use crate::game::fight::{self, Fight};

pub const NETHER_BRICK_SLAB: i16 = 6;

const GEAR: GearOdds = GearOdds {
    armor: [0.0, 0.0, 0.005, 0.02],
    enchanted_armor: [0.0, 0.0, 0.05, 0.1],
    enchanted_weapon: [0.0, 0.0, 0.005, 0.0125],
};

pub const RULES: Rules = Rules {
    handling: Handling {
        efficiency_elsewhere: 1.0,
        sneaking_skips_blocks: false,
        drops_whole_stacks: false,
        remembers_held_slot: false,
        cauldrons_take_every_click: true,
        leaves_keep_marks: true,
        ..v1_4_7::RULES.handling
    },
    wild: Wild {
        gear: Gear::ByDifficulty(&GEAR),
        ..v1_4_7::RULES.wild
    },
    fight: Fight {
        protection: fight::STRONG_PROTECTION,
        armor_perks: false,
        ..v1_4_7::RULES.fight
    },
    ..v1_4_7::RULES
};

pub const DATA: Data = Data {
    unknown_ids: &[146..=199, 401..=1000],
    unknown_recipes: &[
        CRACKED_BRICKS,
        (blocks::SNOW_LAYER as i16, 0),
        (blocks::STONE_SLAB as i16, NETHER_BRICK_SLAB),
        (items::FIREWORKS, 0),
        (items::FIREWORK_CHARGE, 0),
    ],
    unknown_enchantments: &[enchant::THORNS],
    ..v1_4_7::DATA
};

pub static VERSION: Version = Version {
    name: "1.4.5",
    also: &["1.4.4"],
    protocol: 49,
    api: "1.4.5",
    wire: &v1_4_7::wire::Packets {
        turns_objects: false,
        wide_maps: true,
        tags_shown_items: true,
        tags_dropped_items: true,
    },
    data: DATA,
    rules: RULES,
};
