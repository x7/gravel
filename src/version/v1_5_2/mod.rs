mod fight;
mod incoming;
mod loot;
pub mod wire;

use super::{Data, Ground, Rooms, Rules, Version, v1_6_1, v1_6_2, v1_6_4, v1_7_10};
use crate::data::{effects, items};
use crate::game::mob::MobKind;

pub const RULES: Rules = Rules {
    missing_commands: &[
        v1_7_10::NEWER_COMMANDS,
        v1_6_4::NEWER_COMMANDS,
        v1_6_2::NEWER_COMMANDS,
        &["playsound", "spreadplayers"],
    ],
    missing_game_rules: &[v1_7_10::NEWER_GAME_RULES, &["doDaylightCycle", "naturalRegeneration"]],
    last_effect: effects::WITHER,
    missing_mobs: &[MobKind::Rabbit, MobKind::Endermite, MobKind::Guardian, MobKind::Horse],
    clicks_leave_vehicles: true,
    panic_speed: Some(0.38),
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
