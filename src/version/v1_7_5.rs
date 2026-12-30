use super::{Rules, Version, v1_7_10};

const RULES: Rules = Rules {
    people_by_name: true,
    ..v1_7_10::RULES
};

pub static VERSION: Version = Version {
    name: "1.7.5",
    also: &["1.7.2", "1.7.3", "1.7.4"],
    protocol: 4,
    api: "1.7.5",
    wire: &v1_7_10::wire::Packets { sends_skins: false },
    data: v1_7_10::DATA,
    rules: RULES,
};
