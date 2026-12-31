mod incoming;
pub mod wire;

use super::{Copies, Data, Gear, Ground, Handling, Missing, Place, Rare, Rooms, Rules, Vein, Version, Wild};
use crate::data::blocks::{self, BlockState};
use crate::data::{effects, items};
use crate::game::mob::MobKind;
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

fn danger(place: &Place) -> f32 {
    const CALM_DAYS: i64 = 72000;

    let time = ((place.day_time - CALM_DAYS) as f32 / 1440000.0).clamp(0.0, 1.0) * 0.25;
    let lived_in = (place.inhabited as f32 / 3600000.0).min(1.0) * [0.75, 1.0][(place.difficulty == 3) as usize];
    let local = (lived_in + (place.moonlight * 0.25).min(time)) * [1.0, 0.5][(place.difficulty == 1) as usize];
    let whole = (0.75 + time + local) * place.difficulty as f32;

    ((whole - 2.0) / 2.0).clamp(0.0, 1.0)
}

pub const RULES: Rules = Rules {
    spectators: true,
    picks_entities: true,
    whole_spot_shift: [0.5, 0.0],
    enchanting_takes_lapis: true,
    missing_commands: Missing {
        names: &[],
        newer: None,
    },
    missing_game_rules: Missing {
        names: &[],
        newer: None,
    },
    last_effect: effects::SATURATION,
    missing_mobs: &[],
    tnt_blast_height: 0.061_25,
    charged_creepers_behead: true,
    numbered_saves: false,
    one_clock: false,
    exact_numbers: false,
    plain_texts: false,
    hooks_saved_in_wall: false,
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
    anvil: anvil::work_on,
    trades: Market::Careers,
    repriced: &[],
    handling: Handling {
        simple_dispensers: false,
        repeaters_lock: true,
        beacon_step: 10.0,
        springs_stack: true,
        meal_ripens: false,
        fortune_grows_food: true,
        snow_piles_up: true,
        efficiency_elsewhere: 0.0,
        sneaking_skips_blocks: true,
        drops_whole_stacks: true,
        armor_goes_on_by_hand: true,
        names_are_shown: true,
        deaths_tell_more: true,
        joins_end_with_dot: false,
        liquids_are_items: false,
        books_take_one_enchantment: false,
        shallow_water_breaks_falls: true,
        deepest_snow: 6,
        torch_posts: &[blocks::GLASS, blocks::STAINED_GLASS, blocks::COBBLESTONE_WALL],
        anvil_side: Face::clockwise,
        buttons_lie_flat: true,
        levers_land_anyhow: false,
        trapdoors_hang_high: true,
        logs_follow_eyes: false,
        remembers_held_slot: true,
        hears_own_noises: false,
        hoppers_sound_wooden: false,
        repair_bonus: 5,
        leather_takes_dye: true,
        book_copies: Copies::Numbered,
        compass_draws_map: false,
        map_middle: |spot, size| ((spot + 64.0) / size as f64).floor() as i32 * size + size / 2 - 64,
    },
    wild: Wild {
        baby_zombies: true,
        chicken_jockeys: true,
        slimes_follow_moon: true,
        squids_need_water: true,
        eggs_make_babies: true,
        skilled_archers: true,
        zombie_sight: 40.0,
        zombies_call_for_help: true,
        burning_zombies_ignite: true,
        gear: Gear::ByPlace(danger),
        pig_food: &[items::CARROT],
        chicken_food: &[items::WHEAT_SEEDS],
        babies_eat: true,
        lovers_keep_eating: false,
        mooshrooms_wear_shears: true,
        witches_cackle: false,
        own_footsteps: true,
        armed_mobs_swing: &[MobKind::Zombie, MobKind::Skeleton, MobKind::PigZombie],
        bites: &[],
        stares_freeze_endermen: false,
        endermen_gasp: true,
        enderman_rush: [0.0, 0.15],
        pigman_rush: 0.05,
        tiny_slimes_hop_quietly: false,
        wolves_wear_collars: true,
        zombies_infect: true,
        rare: &[
            Rare {
                mob: MobKind::Zombie,
                items: &[items::IRON_INGOT, items::CARROT, items::POTATO],
                may_glow: false,
            },
            Rare {
                mob: MobKind::PigZombie,
                items: &[items::GOLD_INGOT],
                may_glow: false,
            },
        ],
    },
    fight: fight::MODERN,
    ground: Ground {
        classic: false,
        ceiling: 256,
        veins: VEINS,
        veins_reach_their_end: false,
        red_sandstone: true,
        monuments: true,
        silverfish_veins: 7,
        starts_mine: |random| random.double() < 0.004,
        digs_any_soil: true,
        big_oaks_share_size: false,
        compass: [Face::North, Face::East, Face::South, Face::West],
        trees_push_through: true,
        boulders_sink_last: false,
        swamp_puddles: true,
        deserts_have_lakes: false,
        nether_hides_treasure: true,
        nether_forks_share_dice: false,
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
        mine_chests_ride: true,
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
    unknown_ids: &[],
    unknown_recipes: &[],
    own_recipes: &[],
    never_stacked: &[],
    unknown_enchantments: &[],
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
