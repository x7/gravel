use super::{Data, Dawn, Rules, Version, Wild, b1_4, b1_7, with};
use crate::game::herds::Fauna;
use crate::game::mob::MobKind;

const MOBS: usize = b1_4::RULES.missing_mobs.len() + 1;

pub const RULES: Rules = Rules {
    missing_mobs: &with::<_, MOBS>(b1_4::RULES.missing_mobs, &[MobKind::Wolf]),
    dawn: Dawn {
        beds_forget: true,
        sheep_come_in_gray: true,
        slimes_hide_their_size: true,
    },
    wild: Wild {
        fauna: Fauna {
            farm: &[
                b1_7::prowler(MobKind::Sheep),
                b1_7::prowler(MobKind::Pig),
                b1_7::prowler(MobKind::Chicken),
                b1_7::prowler(MobKind::Cow),
            ],
            ..b1_4::RULES.wild.fauna
        },
        simple_reach: 1.5,
        ..b1_4::RULES.wild
    },
    ..b1_4::RULES
};

pub const DATA: Data = Data {
    unknown_ids: &[27..=34, 36..=36, 95..=199, 357..=1000, 2258..=2267],
    ..b1_4::DATA
};

pub static VERSION: Version = Version {
    name: "b1.3_01",
    also: &["b1.3", "beta 1.3_01", "beta 1.3"],
    protocol: 9,
    api: "b1.3_01",
    wire: &b1_4::wire::Packets,
    data: DATA,
    rules: RULES,
};
