use bytes::Bytes;

use super::{Primal, Rules, Version, a1_2_2, a1_2_6};
use crate::net::packets::{Metadata, Placed, Wire};
use crate::version::a1_2_2::Packets as Newer;
use crate::world::position::Vec3;

const RULES: Rules = Rules {
    primal: Primal {
        state_signals: &[],
        ..a1_2_2::RULES.primal
    },
    ..a1_2_2::RULES
};

struct Packets;

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer
    }

    fn spawn_mob(&self, entity: i32, kind: u8, placed: &Placed, metadata: &Metadata) -> Bytes {
        const SHEEP: u8 = 91;
        const CHICKEN: u8 = 93;

        let known = match kind {
            SHEEP..=CHICKEN => SHEEP,
            _ => kind,
        };

        self.based_on().spawn_mob(entity, known, placed, metadata)
    }

    fn velocity(&self, _entity: i32, _motion: Vec3) -> Bytes {
        Bytes::new()
    }

    fn attach(&self, _entity: i32, _to: Option<i32>, _leash: bool) -> Bytes {
        Bytes::new()
    }
}

pub static VERSION: Version = Version {
    name: "a1.2.1_01",
    also: &[
        "a1.2.1",
        "a1.2.0_02",
        "a1.2.0_01",
        "a1.2.0",
        "alpha 1.2.1_01",
        "alpha 1.2.1",
        "alpha 1.2.0_02",
        "alpha 1.2.0_01",
        "alpha 1.2.0",
    ],
    protocol: 3,
    api: "a1.2.1_01",
    wire: &Packets,
    data: a1_2_6::DATA,
    rules: RULES,
};
