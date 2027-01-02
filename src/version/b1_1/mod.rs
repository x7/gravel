pub mod incoming;
pub mod wire;

use super::{Crude, Data, Ground, LeafMark, Rules, Version, Wild, b1_2, with};
use crate::data::blocks;
use crate::game::herds::Fauna;
use crate::game::mob::MobKind;

const MOBS: usize = b1_2::RULES.missing_mobs.len() + 1;
const NEVER_SMELTED: usize = b1_2::DATA.never_smelted.len() + 1;

pub const RULES: Rules = Rules {
    missing_mobs: &with::<_, MOBS>(b1_2::RULES.missing_mobs, &[MobKind::Squid]),
    leaf_mark: Some(LeafMark { mask: 15, sign: 7 }),
    crude: Crude {
        saddles_need_a_hit: true,
        wool_is_white: true,
        riders_are_marked: true,
    },
    wild: Wild {
        fauna: Fauna {
            crowds: [112, 22],
            tries_per_herd: 50,
            ..b1_2::RULES.wild.fauna
        },
        ..b1_2::RULES.wild
    },
    ground: Ground {
        woods_agree: true,
        ..b1_2::RULES.ground
    },
    ..b1_2::RULES
};

pub const DATA: Data = Data {
    unknown_ids: &[21..=34, 36..=36, 92..=199, 351..=1000, 2258..=2267],
    never_smelted: &with::<_, NEVER_SMELTED>(b1_2::DATA.never_smelted, &[blocks::LOG]),
    ..b1_2::DATA
};

pub static VERSION: Version = Version {
    name: "b1.1_02",
    also: &["beta 1.1_02"],
    protocol: 8,
    api: "b1.1_02",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
