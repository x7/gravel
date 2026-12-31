use super::{Rules, Version, v1_6_2, v1_6_4};

pub const RULES: Rules = v1_6_2::RULES;

pub static VERSION: Version = Version {
    name: "1.6.1",
    also: &[],
    protocol: 73,
    api: "1.6.1",
    wire: &v1_6_4::wire::Packets {
        sends_modifiers: false,
        opens_signs: false,
    },
    data: v1_6_4::DATA,
    rules: RULES,
};
