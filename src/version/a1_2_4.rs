use super::{Primal, Rules, Version, a1_2_5, a1_2_6};

pub const RULES: Rules = Rules {
    primal: Primal {
        armor_hides_death: true,
        thin_snow_gives_balls: false,
        ..a1_2_5::RULES.primal
    },
    ..a1_2_5::RULES
};

pub static VERSION: Version = Version {
    name: "a1.2.4_01",
    also: &["alpha 1.2.4_01"],
    protocol: 6,
    api: "a1.2.4_01",
    wire: &a1_2_6::wire::Packets,
    data: a1_2_6::DATA,
    rules: RULES,
};
