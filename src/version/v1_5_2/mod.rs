mod fight;
pub mod incoming;
mod loot;
pub mod wire;

use super::{Data, Gear, GearOdds, Ground, Handling, Missing, Rooms, Rules, Version, Wild, v1_6_1, v1_6_4};
use crate::data::{effects, items};
use crate::game::mob::MobKind;

const GEAR: GearOdds = GearOdds {
    armor: [0.0, 0.0, 0.05, 0.07],
    enchanted_armor: [0.0, 0.0, 0.25, 0.5],
    enchanted_weapon: [0.0, 0.0, 0.1, 0.2],
};

pub const RULES: Rules = Rules {
    missing_commands: Missing {
        names: &["playsound", "spreadplayers"],
        newer: Some(&v1_6_1::RULES.missing_commands),
    },
    missing_game_rules: Missing {
        names: &["doDaylightCycle", "naturalRegeneration"],
        newer: Some(&v1_6_1::RULES.missing_game_rules),
    },
    last_effect: effects::WITHER,
    missing_mobs: &[MobKind::Rabbit, MobKind::Endermite, MobKind::Guardian, MobKind::Horse],
    clicks_leave_vehicles: true,
    panic_speed: Some(0.38),
    handling: Handling {
        joins_end_with_dot: true,
        ..v1_6_1::RULES.handling
    },
    wild: Wild {
        baby_zombies: false,
        vanishing: &[MobKind::Ocelot],
        vanishing_after: 0,
        stares_freeze_endermen: true,
        gear: Gear::ByDifficulty(&GEAR),
        ..v1_6_1::RULES.wild
    },
    fight: fight::FIGHT,
    ground: Ground {
        deserts_have_lakes: true,
        ..v1_6_1::RULES.ground
    },
    rooms: Rooms {
        fortress_chests: false,
        never_in_chests: &[items::SADDLE],
        stock_dungeon: loot::stock_dungeon,
        ..v1_6_1::RULES.rooms
    },
    ..v1_6_1::RULES
};

pub const DATA: Data = Data {
    blocks: include_str!("../../../data/1.5.2/blocks.json"),
    items: include_str!("../../../data/1.5.2/items.json"),
    recipes: include_str!("../../../data/1.5.2/recipes.json"),
    ..v1_6_4::DATA
};

pub static VERSION: Version = Version {
    name: "1.5.2",
    also: &[],
    protocol: 61,
    api: "1.5.2",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
