use super::{Rules, Version, v1_6_4};

const MISSING_COMMANDS: &[&str] = &[
    "achievement",
    "blockdata",
    "clone",
    "entitydata",
    "execute",
    "fill",
    "particle",
    "replaceitem",
    "setblock",
    "setidletimeout",
    "setworldspawn",
    "stats",
    "summon",
    "tellraw",
    "testforblock",
    "testforblocks",
    "title",
    "trigger",
    "worldborder",
];

pub const RULES: Rules = Rules {
    missing_commands: MISSING_COMMANDS,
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
