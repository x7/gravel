pub mod wire;

use super::v1_7_10::CRACKED_BRICKS;
use super::{Aimed, Archery, Data, Gear, GearOdds, Ground, Handling, Missing, Rooms, Rules, Version, Wild, v1_5_2};
use crate::data::blocks;
use crate::game::fight::Fight;
use crate::game::mob::MobKind;

const GEAR: GearOdds = GearOdds {
    armor: [0.0, 0.0, 0.05, 0.02],
    enchanted_armor: [0.0, 0.0, 0.07, 0.17],
    enchanted_weapon: [0.0, 0.0, 0.05, 0.1],
};

pub const RULES: Rules = Rules {
    missing_commands: Missing {
        names: &["effect", "scoreboard", "testfor"],
        newer: Some(&v1_5_2::RULES.missing_commands),
    },
    handling: Handling {
        simple_dispensers: true,
        beacon_step: 8.0,
        springs_stack: false,
        meal_ripens: true,
        fortune_grows_food: false,
        snow_piles_up: false,
        efficiency_elsewhere: 0.08,
        armor_goes_on_by_hand: false,
        names_are_shown: false,
        deaths_tell_more: false,
        levers_land_anyhow: true,
        vehicles_drop_in_creative: true,
        ..v1_5_2::RULES.handling
    },
    wild: Wild {
        archery: Archery {
            aims_at: Aimed::Eyes(0.7),
            ..v1_5_2::RULES.wild.archery
        },
        slimes_follow_moon: false,
        wither_skeleton_height: 2.16,
        big_babies: true,
        skilled_archers: false,
        zombie_sight: 16.0,
        bites: &[(MobKind::Wolf, 2.0), (MobKind::Zombie, 4.0)],
        zombies_call_for_help: false,
        lovers_keep_eating: true,
        burning_zombies_ignite: false,
        gear: Gear::ByDifficulty(&GEAR),
        ..v1_5_2::RULES.wild
    },
    fight: Fight {
        hurt_zombies_rage: false,
        blasts_hit_back: false,
        ..v1_5_2::RULES.fight
    },
    ground: Ground {
        nether_hides_treasure: false,
        nether_caves_share_dice: true,
        ..v1_5_2::RULES.ground
    },
    carts_saved_by_number: true,
    rooms: Rooms {
        mine_chests_ride: false,
        ..v1_5_2::RULES.rooms
    },
    ..v1_5_2::RULES
};

pub const DATA: Data = Data {
    unknown_ids: &[146..=199, 404..=1000],
    unknown_recipes: &[CRACKED_BRICKS, (blocks::SNOW_LAYER as i16, 0)],
    ..v1_5_2::DATA
};

pub static VERSION: Version = Version {
    name: "1.4.7",
    also: &["1.4.6"],
    protocol: 51,
    api: "1.4.7",
    wire: &wire::Packets {
        turns_objects: true,
        wide_maps: true,
        tags_shown_items: true,
        tags_dropped_items: true,
    },
    data: DATA,
    rules: RULES,
};
