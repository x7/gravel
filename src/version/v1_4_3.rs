use super::{Missing, Rules, Version, Wild, v1_4_5, v1_4_7};

pub const RULES: Rules = Rules {
    missing_commands: Missing {
        names: &["enchant"],
        newer: Some(&v1_4_5::RULES.missing_commands),
    },
    wild: Wild {
        squids_need_water: false,
        eggs_make_babies: false,
        ..v1_4_5::RULES.wild
    },
    ..v1_4_5::RULES
};

pub static VERSION: Version = Version {
    name: "1.4.3",
    also: &[],
    protocol: 48,
    api: "1.4.3",
    wire: &v1_4_7::wire::Packets {
        turns_objects: false,
        wide_maps: false,
        tags_shown_items: true,
        tags_dropped_items: true,
    },
    data: v1_4_5::DATA,
    rules: RULES,
};
