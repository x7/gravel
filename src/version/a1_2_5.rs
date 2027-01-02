use super::{Ground, Primal, Rules, Version, a1_2_6};

pub const RULES: Rules = Rules {
    primal: Primal {
        safe_ticks: 0,
        ..a1_2_6::RULES.primal
    },
    ground: Ground {
        lakes: false,
        ..a1_2_6::RULES.ground
    },
    ..a1_2_6::RULES
};

pub static VERSION: Version = Version {
    name: "a1.2.5",
    also: &["alpha 1.2.5"],
    protocol: 6,
    api: "a1.2.5",
    wire: &a1_2_6::wire::Packets,
    data: a1_2_6::DATA,
    rules: RULES,
};
