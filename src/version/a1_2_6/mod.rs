pub mod incoming;
pub mod wire;

use std::time::Duration;

use super::{Data, Ground, Primal, Rules, Version, b1_0, b1_1, with};
use crate::data::items;

const STACKS: usize = b1_1::DATA.own_stacks.len() + 1;

pub const RULES: Rules = Rules {
    primal: Primal {
        players_keep_their_items: true,
        silence_limit: Duration::from_secs(60),
        leaves_rot: false,
        eggs_fly: false,
        mobs_show_their_gear: false,
        ..b1_0::RULES.primal
    },
    ground: Ground {
        lava_bakes_shores: false,
        ..b1_0::RULES.ground
    },
    ..b1_0::RULES
};

pub const DATA: Data = Data {
    own_stacks: &with::<_, STACKS>(b1_1::DATA.own_stacks, &[(items::EGG, 64)]),
    ..b1_1::DATA
};

pub static VERSION: Version = Version {
    name: "a1.2.6",
    also: &["alpha 1.2.6"],
    protocol: 6,
    api: "a1.2.6",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
