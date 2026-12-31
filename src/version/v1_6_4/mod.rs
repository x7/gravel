pub mod incoming;
pub mod stats;
pub mod wire;

use super::{Copies, Data, Ground, Handling, Missing, Rooms, Rules, Vein, Version, Wild, v1_7_10};
use crate::data::blocks::{self, BlockState};
use crate::data::items;
use crate::world::generator::structures::loot::plain_book;

const VEINS: &[Vein] = &[
    (BlockState::new(blocks::DIRT, 0), 33, 20, 128),
    (BlockState::new(blocks::GRAVEL, 0), 33, 10, 128),
    (BlockState::new(blocks::COAL_ORE, 0), 17, 20, 128),
    (BlockState::new(blocks::IRON_ORE, 0), 9, 20, 64),
    (BlockState::new(blocks::GOLD_ORE, 0), 9, 2, 32),
    (BlockState::new(blocks::REDSTONE_ORE, 0), 8, 8, 16),
    (BlockState::new(blocks::DIAMOND_ORE, 0), 8, 1, 16),
];

pub const RULES: Rules = Rules {
    missing_commands: Missing {
        names: &[
            "achievement",
            "setblock",
            "setworldspawn",
            "summon",
            "tellraw",
            "testforblock",
        ],
        newer: Some(&v1_7_10::RULES.missing_commands),
    },
    people_by_name: true,
    clients_keep_stats: true,
    only_fish_bite: true,
    pots_are_numbered: true,
    exact_numbers: true,
    biggest_portal: [2, 3],
    portals_know_their_side: false,
    ground: Ground {
        classic: true,
        ceiling: 128,
        veins: VEINS,
        starts_mine: |random| random.double() < 0.01,
        ..v1_7_10::RULES.ground
    },
    rooms: Rooms {
        enchant_book: plain_book,
        wells_never_sandy: true,
        ..v1_7_10::RULES.rooms
    },
    handling: Handling {
        liquids_are_items: true,
        books_take_one_enchantment: true,
        book_copies: Copies::Never,
        bobbers_stick: true,
        ..v1_7_10::RULES.handling
    },
    wild: Wild {
        chicken_jockeys: false,
        mooshrooms_wear_shears: false,
        big_children: true,
        ..v1_7_10::RULES.wild
    },
    ..v1_7_10::RULES
};

pub const DATA: Data = Data {
    blocks: include_str!("../../../data/1.6.4/blocks.json"),
    items: include_str!("../../../data/1.6.4/items.json"),
    foods: include_str!("../../../data/1.6.4/foods.json"),
    recipes: include_str!("../../../data/1.6.4/recipes.json"),
    enchantments: include_str!("../../../data/1.6.4/enchantments.json"),
    never_stacked: &[items::WRITTEN_BOOK],
    ..v1_7_10::DATA
};

pub static VERSION: Version = Version {
    name: "1.6.4",
    also: &[],
    protocol: 78,
    api: "1.6.4",
    wire: &wire::Packets {
        sends_modifiers: true,
        opens_signs: true,
    },
    data: DATA,
    rules: RULES,
};
