pub mod incoming;
pub mod wire;

use super::v1_1::ladder;
use super::{Bare, Data, LeafMark, Missing, Olden, Rules, Version, Wild, b1_5, b1_8, with};
use crate::data::blocks;
use crate::game::fight::Fight;
use crate::game::mob::MobKind;

const RECIPES: usize = b1_5::DATA.own_recipes.len() + 1;
const PLAIN: usize = b1_5::RULES.olden.plain_blocks.len() + 1;

pub const RULES: Rules = Rules {
    missing_commands: Missing {
        names: &["toggledownfall"],
        newer: Some(&b1_5::RULES.missing_commands),
    },
    leaf_mark: Some(LeafMark { mask: 4, sign: 4 }),
    bare: Bare {
        skies_stay_clear: true,
        people_land_on_water: true,
        one_sapling: true,
        seeds_need_a_farmer: true,
        pumpkins_look_away: true,
        fluids_hold_anything: true,
        ladders_skip_gaps: true,
        nobody_times_flight: true,
        snow_bears_nothing: true,
        current_push: 0.004,
    },
    olden: Olden {
        plain_blocks: &with::<_, PLAIN>(b1_5::RULES.olden.plain_blocks, &[blocks::SAPLING]),
        ..b1_5::RULES.olden
    },
    wild: Wild {
        doors_stop_mobs: true,
        lava_tempts_mobs: true,
        lingering: &[MobKind::Slime, MobKind::Ghast],
        burning_pigs_stay_raw: true,
        ..b1_5::RULES.wild
    },
    fight: Fight {
        strike: b1_8::strike,
        ..b1_5::RULES.fight
    },
    ..b1_5::RULES
};

pub const DATA: Data = Data {
    unknown_ids: &[27..=34, 36..=36, 96..=199, 358..=1000, 2258..=2267],
    own_recipes: &with::<_, RECIPES>(&[ladder(1)], b1_5::DATA.own_recipes),
    ..b1_5::DATA
};

pub static VERSION: Version = Version {
    name: "b1.4_01",
    also: &["b1.4", "beta 1.4_01", "beta 1.4"],
    protocol: 10,
    api: "b1.4_01",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
