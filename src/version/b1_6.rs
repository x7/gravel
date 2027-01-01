use super::{Basics, Data, Ground, Rules, Version, Wild, b1_7, with};
use crate::data::blocks;
use crate::version::b1_7::wire;

const HARDNESS: usize = b1_7::DATA.own_hardness.len() + 1;

pub const RULES: Rules = Rules {
    basics: Basics {
        placed_leaves: |_| 0,
        bare_fences: true,
        woolly_webs: true,
        digging_lights_tnt: true,
        dust_ignores_repeaters: true,
        ..b1_7::RULES.basics
    },
    ground: Ground {
        skewed_clay: true,
        ..b1_7::RULES.ground
    },
    wild: Wild {
        fleece: [1, 3],
        hits_shear_sheep: true,
        squids_stay: true,
        ..b1_7::RULES.wild
    },
    ..b1_7::RULES
};

pub const DATA: Data = Data {
    unknown_ids: &[29..=29, 33..=34, 36..=36, 97..=199, 359..=1000, 2258..=2267],
    own_hardness: &with::<_, HARDNESS>(b1_7::DATA.own_hardness, &[(blocks::WEB, 0.0)]),
    own_drops: |state| match state.id() {
        blocks::WEB => Some((blocks::WEB as i16, 1, 0)),
        _ => (b1_7::DATA.own_drops)(state),
    },
    ..b1_7::DATA
};

pub static VERSION: Version = Version {
    name: "b1.6.6",
    also: &[
        "b1.6",
        "b1.6.1",
        "b1.6.2",
        "b1.6.3",
        "b1.6.4",
        "b1.6.5",
        "beta 1.6.6",
        "beta 1.6.5",
        "beta 1.6.4",
        "beta 1.6.3",
        "beta 1.6.2",
        "beta 1.6.1",
        "beta 1.6",
    ],
    protocol: 13,
    api: "b1.6.6",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
