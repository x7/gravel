use super::{Version, b1_1};

pub static VERSION: Version = Version {
    name: "b1.1_01",
    also: &["b1.1", "beta 1.1_01", "beta 1.1"],
    protocol: 7,
    api: "b1.1_01",
    wire: &b1_1::wire::Packets,
    data: b1_1::DATA,
    rules: b1_1::RULES,
};
