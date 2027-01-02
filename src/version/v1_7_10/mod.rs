mod anvil;
pub mod incoming;
mod loot;
mod trades;
pub mod wire;

use super::{
    Copies, Data, Gear, Ground, Handling, Missing, Olden, OwnBoxes, Place, Rooms, Rules, Saves, Vein, Version, Wild,
    v1_8_9,
};
use crate::data::blocks::{self, BlockState};
use crate::data::items;
use crate::game::cats::Cats;
use crate::game::mob::MobKind;
use crate::game::trading::Market;
use crate::world::generator::structures::loot::{rich_book, stock_dungeon};
use crate::world::generator::structures::{keep, paint};
use crate::world::position::Face;

fn level_cost(level: i32) -> i32 {
    match level {
        30.. => 62 + (level - 30) * 7,
        15.. => 17 + (level - 15) * 3,
        _ => 17,
    }
}

const VEINS: &[Vein] = &[
    (BlockState::new(blocks::DIRT, 0), 33, 20, 256),
    (BlockState::new(blocks::GRAVEL, 0), 33, 10, 256),
    (BlockState::new(blocks::COAL_ORE, 0), 17, 20, 128),
    (BlockState::new(blocks::IRON_ORE, 0), 9, 20, 64),
    (BlockState::new(blocks::GOLD_ORE, 0), 9, 2, 32),
    (BlockState::new(blocks::REDSTONE_ORE, 0), 8, 8, 16),
    (BlockState::new(blocks::DIAMOND_ORE, 0), 8, 1, 16),
];

fn danger(place: &Place) -> f32 {
    let hard = place.difficulty == 3;
    let lived_in = (place.inhabited as f32 / 3600000.0).min(1.0) * [0.75, 1.0][hard as usize];
    let ret = (lived_in + place.moonlight * 0.25) * [1.0, 0.5][(place.difficulty == 1) as usize];

    ret.min([1.0, 1.5][hard as usize])
}

pub const RULES: Rules = Rules {
    spectators: false,
    picks_entities: false,
    whole_spot_shift: [0.5, 0.5],
    enchanting_takes_lapis: false,
    missing_commands: Missing {
        names: &[
            "blockdata",
            "clone",
            "entitydata",
            "execute",
            "fill",
            "particle",
            "replaceitem",
            "stats",
            "testforblocks",
            "title",
            "trigger",
            "worldborder",
        ],
        newer: None,
    },
    missing_game_rules: Missing {
        names: &[
            "doEntityDrops",
            "logAdminCommands",
            "randomTickSpeed",
            "reducedDebugInfo",
            "sendCommandFeedback",
            "showDeathMessages",
        ],
        newer: None,
    },
    last_effect: v1_8_9::RULES.last_effect,
    missing_mobs: &[MobKind::Endermite, MobKind::Guardian, MobKind::Rabbit],
    tnt_blast_height: 0.49,
    charged_creepers_behead: false,
    numbered_saves: true,
    saves: Saves::Sections,
    build_height: 256,
    one_clock: false,
    exact_numbers: false,
    plain_texts: true,
    hooks_saved_in_wall: true,
    hooks_turned_around: false,
    carts_saved_by_number: false,
    people_by_name: false,
    clients_keep_stats: false,
    only_fish_bite: false,
    pots_are_numbered: false,
    clicks_leave_vehicles: false,
    panic_speed: None,
    biggest_portal: [21, 21],
    portals_know_their_side: true,
    level_cost,
    leaf_mark: v1_8_9::RULES.leaf_mark,
    anvil: anvil::work_on,
    trades: Market::Luck(&trades::JOBS),
    repriced: &[],
    primal: v1_8_9::RULES.primal,
    crude: v1_8_9::RULES.crude,
    raw: v1_8_9::RULES.raw,
    dawn: v1_8_9::RULES.dawn,
    bare: v1_8_9::RULES.bare,
    early: v1_8_9::RULES.early,
    basics: v1_8_9::RULES.basics,
    handling: Handling {
        carts_start_high: true,
        book_copies: Copies::Alike,
        hoppers_sound_wooden: true,
        map_middle: |spot, size| (spot / size as f64 + 0.5).floor() as i32 * size,
        deepest_snow: 7,
        torch_posts: &[blocks::GLASS, blocks::COBBLESTONE_WALL],
        anvil_side: |facing| facing.clockwise().opposite(),
        buttons_lie_flat: false,
        silk_wakes_silverfish: true,
        shears_wear_on_wool: false,
        mushroom_cap: 0,
        ..v1_8_9::RULES.handling
    },
    olden: Olden {
        ore_needs_a_step: true,
        ..v1_8_9::RULES.olden
    },
    pace: v1_8_9::RULES.pace,
    wild: Wild {
        cats: Cats::Hesitant,
        lightning_makes_witches: false,
        own_sizes: &[
            (MobKind::Zombie, (0.6, 1.8)),
            (MobKind::PigZombie, (0.6, 1.8)),
            (MobKind::Witch, (0.6, 1.8)),
            (MobKind::SnowMan, (0.4, 1.8)),
            (MobKind::Chicken, (0.3, 0.7)),
            (MobKind::Ocelot, (0.6, 0.8)),
            (MobKind::Silverfish, (0.3, 0.7)),
            (MobKind::Wither, (0.9, 4.0)),
        ],
        slime_width: 0.6,
        wither_skeleton_height: 2.34,
        simple_minded: &[
            MobKind::Spider,
            MobKind::CaveSpider,
            MobKind::PigZombie,
            MobKind::Enderman,
            MobKind::Silverfish,
            MobKind::Blaze,
        ],
        gear: Gear::ByPlace(danger),
        witches_cackle: true,
        armed_mobs_swing: &[MobKind::Zombie, MobKind::Skeleton],
        bites: &[(MobKind::Wolf, 2.0)],
        enderman_rush: [0.0176; 2],
        pigman_rush: 0.076,
        chicken_food: &[
            items::WHEAT_SEEDS,
            items::MELON_SEEDS,
            items::PUMPKIN_SEEDS,
            items::NETHER_WART,
        ],
        babies_eat: false,
        ..v1_8_9::RULES.wild
    },
    fight: v1_8_9::RULES.fight,
    ground: Ground {
        classic: false,
        climatic: false,
        skewed_clay: false,
        rounds_to_zero: false,
        turned_shores: false,
        woods_agree: false,
        sand_never_hardens: false,
        ceiling: 256,
        veins: VEINS,
        veins_reach_their_end: true,
        red_sandstone: false,
        monuments: false,
        own_shapes: &[],
        jungles: true,
        hills_and_beaches: true,
        has_cold_zones: true,
        homes: v1_8_9::RULES.ground.homes,
        taigas_freeze: false,
        shade_deepens: false,
        mines_bridge_gaps: true,
        wells: true,
        farms_mix_crops: true,
        warmth_blends: false,
        lakes_reach_bedrock: false,
        temples: true,
        fortresses: true,
        sandstone_towns: true,
        emeralds: true,
        cocoa: true,
        second_flower: BlockState::new(blocks::RED_FLOWER, 0),
        silverfish_veins: 7,
        starts_mine: |random| random.double() < 0.004,
        digs_any_soil: false,
        big_oaks_share_size: true,
        compass: [Face::South, Face::West, Face::North, Face::East],
        trees_push_through: false,
        boulders_sink_last: true,
        swamp_puddles: false,
        lakes: true,
        lava_bakes_shores: true,
        deserts_have_lakes: false,
        nether_hides_treasure: true,
        nether_caves_share_dice: false,
        tall_plant_top: 8,
        tulips: [4, 5, 6, 7],
        pumpkin_faces: [0, 1, 2, 3],
        forest_flowers: &[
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
        loot: loot::loot,
        fortress_chests: true,
        smithy_chests: true,
        lowest_house: 64,
        firm_roads: false,
        mine_chests_ride: true,
        deepest_mine: 8,
        crossings_turn: true,
        fourth_way: |random| random.below(3) > 0,
        keep_choices: keep::CHOICES,
        never_in_chests: &[],
        stock_dungeon,
        chest_facing: paint::away_from_walls,
        furnaces_face_the_room: true,
        torches_find_walls: true,
        enchant_book: rich_book,
        temple_trim: blocks::WOOL,
        unturned: 0,
        wells_never_sandy: false,
        hut_pot: 7,
    },
};

pub const CRACKED_BRICKS: (i16, i16) = (blocks::STONE_BRICK as i16, 2);

const fn cake(eaten: u8) -> [f64; 6] {
    [0.0625 + eaten as f64 * 0.125, 0.0, 0.0625, 0.9375, 0.4375, 0.9375]
}

pub const CAKE: OwnBoxes = (blocks::CAKE, &[&[cake(0)], &[cake(1)], &[cake(2)], &[cake(3)], &[cake(4)], &[cake(5)]]);

pub const DATA: Data = Data {
    own_boxes: &[CAKE],
    never_burns: &[blocks::DEAD_BUSH, blocks::FENCE_GATE],
    unknown_recipes: &[CRACKED_BRICKS],
    blocks: include_str!("../../../data/1.7.10/blocks.json"),
    items: include_str!("../../../data/1.7.10/items.json"),
    foods: include_str!("../../../data/1.7.10/foods.json"),
    recipes: include_str!("../../../data/1.7.10/recipes.json"),
    enchantments: include_str!("../../../data/1.7.10/enchantments.json"),
    ..v1_8_9::DATA
};

pub static VERSION: Version = Version {
    name: "1.7.10",
    also: &["1.7", "1.7.6", "1.7.7", "1.7.8", "1.7.9"],
    protocol: 5,
    api: "1.7.10",
    wire: &wire::Packets { sends_skins: true },
    data: DATA,
    rules: RULES,
};
