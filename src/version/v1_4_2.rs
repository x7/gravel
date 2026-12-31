use super::{Data, Handling, Rules, Version, v1_4_3, v1_4_5, v1_4_7};

pub const RULES: Rules = Rules {
    handling: Handling {
        shallow_water_breaks_falls: false,
        hears_own_noises: true,
        trapdoors_fit_slabs: false,
        frames_hold_things: false,
        ..v1_4_3::RULES.handling
    },
    ..v1_4_3::RULES
};

pub const DATA: Data = Data {
    unknown_ids: &[146..=199, 401..=1000, 2267..=2267],
    ..v1_4_5::DATA
};

pub static VERSION: Version = Version {
    name: "1.4.2",
    also: &["1.4", "1.4.1"],
    protocol: 47,
    api: "1.4.2",
    wire: &v1_4_7::wire::Packets {
        turns_objects: false,
        wide_maps: false,
        tags_shown_items: false,
        tags_dropped_items: true,
    },
    data: DATA,
    rules: RULES,
};
