use super::{Rules, Version, v1_6_4, v1_7_10};

pub const NEWER_COMMANDS: &[&str] = &["setidletimeout"];

pub const RULES: Rules = Rules {
    missing_commands: &[v1_7_10::NEWER_COMMANDS, v1_6_4::NEWER_COMMANDS, NEWER_COMMANDS],
    ..v1_6_4::RULES
};

pub static VERSION: Version = Version {
    name: "1.6.2",
    also: &[],
    protocol: 74,
    api: "1.6.2",
    wire: &v1_6_4::wire::Packets {
        sends_modifiers: true,
        opens_signs: true,
    },
    data: v1_6_4::DATA,
    rules: RULES,
};
