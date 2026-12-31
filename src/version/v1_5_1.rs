use super::{Version, v1_5_2};

pub static VERSION: Version = Version {
    name: "1.5.1",
    also: &["1.5"],
    protocol: 60,
    api: "1.5.1",
    wire: &v1_5_2::wire::Packets,
    data: v1_5_2::DATA,
    rules: v1_5_2::RULES,
};
