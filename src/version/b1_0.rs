use super::{Rules, Version, b1_1};

pub const RULES: Rules = Rules {
    leaf_mark: None,
    ..b1_1::RULES
};

pub static VERSION: Version = Version {
    name: "b1.0.2",
    also: &["b1.0_01", "b1.0", "beta 1.0.2", "beta 1.0_01", "beta 1.0"],
    protocol: 7,
    api: "b1.0.2",
    wire: &b1_1::wire::Packets,
    data: b1_1::DATA,
    rules: RULES,
};
