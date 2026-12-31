mod incoming;
pub mod wire;

use super::{Data, Ground, Rooms, Rules, Vein, Version};
use crate::data::blocks::{self, BlockState};
use crate::data::effects;
use crate::game::trading::Market;
use crate::game::{anvil, fight};
use crate::world::generator::structures::{loot, paint};
use crate::world::position::Face;

fn level_cost(level: i32) -> i32 {
    match level {
        30.. => 112 + (level - 30) * 9,
        15.. => 37 + (level - 15) * 5,
        _ => 7 + level * 2,
    }
}

const VEINS: &[Vein] = &[
    (BlockState::new(blocks::DIRT, 0), 33, 10, 256),
    (BlockState::new(blocks::GRAVEL, 0), 33, 8, 256),
    (BlockState::new(blocks::STONE, 3), 33, 10, 80),
    (BlockState::new(blocks::STONE, 1), 33, 10, 80),
    (BlockState::new(blocks::STONE, 5), 33, 10, 80),
    (BlockState::new(blocks::COAL_ORE, 0), 17, 20, 128),
    (BlockState::new(blocks::IRON_ORE, 0), 9, 20, 64),
    (BlockState::new(blocks::GOLD_ORE, 0), 9, 2, 32),
    (BlockState::new(blocks::REDSTONE_ORE, 0), 8, 8, 16),
    (BlockState::new(blocks::DIAMOND_ORE, 0), 8, 1, 16),
];

pub const RULES: Rules = Rules {
    spectators: true,
    picks_entities: true,
    lifts_whole_heights: false,
    enchanting_takes_lapis: true,
    missing_commands: &[],
    missing_game_rules: &[],
    last_effect: effects::SATURATION,
    missing_mobs: &[],
    tnt_blast_height: 0.061_25,
    charged_creepers_behead: true,
    numbered_saves: false,
    exact_numbers: false,
    plain_texts: false,
    hooks_saved_in_wall: false,
    people_by_name: false,
    clients_keep_stats: false,
    only_fish_bite: false,
    pots_are_numbered: false,
    clicks_leave_vehicles: false,
    panic_speed: None,
    biggest_portal: [21, 21],
    portals_know_their_side: true,
    level_cost,
    anvil: anvil::work_on,
    trades: Market::Careers,
    fight: fight::MODERN,
    ground: Ground {
        classic: false,
        ceiling: 256,
        veins: VEINS,
        veins_reach_their_end: false,
        red_sandstone: true,
        monuments: true,
        digs_any_soil: true,
        big_oaks_share_size: false,
        compass: [Face::North, Face::East, Face::South, Face::West],
        trees_push_through: true,
        boulders_sink_last: false,
        swamp_puddles: true,
        deserts_have_lakes: false,
        tall_plant_top: 10,
        tulips: [5, 4, 7, 6],
        pumpkin_faces: [2, 3, 0, 1],
        forest_flowers: &[
            BlockState::new(blocks::YELLOW_FLOWER, 0),
            BlockState::new(blocks::RED_FLOWER, 0),
            BlockState::new(blocks::RED_FLOWER, 0),
            BlockState::new(blocks::RED_FLOWER, 2),
            BlockState::new(blocks::RED_FLOWER, 3),
            BlockState::new(blocks::RED_FLOWER, 4),
            BlockState::new(blocks::RED_FLOWER, 5),
            BlockState::new(blocks::RED_FLOWER, 6),
            BlockState::new(blocks::RED_FLOWER, 7),
            BlockState::new(blocks::RED_FLOWER, 8),
        ],
    },
    rooms: Rooms {
        loot: loot::table,
        fortress_chests: true,
        never_in_chests: &[],
        stock_dungeon: loot::stock_dungeon,
        chest_facing: paint::chest_facing,
        furnaces_face_the_room: false,
        torches_find_walls: false,
        enchant_book: loot::rich_book,
        temple_trim: blocks::STAINED_CLAY,
        unturned: 3,
        wells_never_sandy: false,
        hut_pot: 0,
    },
};

pub const DATA: Data = Data {
    blocks: include_str!("../../../data/1.8.9/blocks.json"),
    items: include_str!("../../../data/1.8.9/items.json"),
    foods: include_str!("../../../data/1.8.9/foods.json"),
    materials: include_str!("../../../data/1.8.9/materials.json"),
    shapes: include_str!("../../../data/1.8.9/blockCollisionShapes.json"),
    recipes: include_str!("../../../data/1.8.9/recipes.json"),
    enchantments: include_str!("../../../data/1.8.9/enchantments.json"),
};

pub static VERSION: Version = Version {
    name: "1.8.9",
    also: &[
        "1.8", "1.8.1", "1.8.2", "1.8.3", "1.8.4", "1.8.5", "1.8.6", "1.8.7", "1.8.8",
    ],
    protocol: 47,
    api: "1.8.8",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
