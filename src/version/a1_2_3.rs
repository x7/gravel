use bytes::Bytes;

use super::{Primal, Rules, Version, a1_2_4, a1_2_6, signal};
use crate::net::codec::PacketWriter;
use crate::net::packets::Wire;
use crate::version::a1_2_6::wire::Packets as Newer;
use crate::world::position::{BlockPos, Vec3};

pub const RULES: Rules = Rules {
    primal: Primal {
        state_signals: &[signal(4, 100, 101), signal(1, 102, 103)],
        missiles_fly: false,
        hits_push_players: false,
        ..a1_2_4::RULES.primal
    },
    ..a1_2_4::RULES
};

pub struct Packets;

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer
    }

    fn explosion(&self, _spot: Vec3, _radius: f32, _broken: &[BlockPos], _push: Vec3) -> Bytes {
        Bytes::new()
    }

    fn status(&self, entity: i32, status: i8) -> Bytes {
        const HURT: i8 = 2;

        match status {
            HURT => PacketWriter::new(0x0b).i32(entity).u8(HURT as u8).finish(),
            _ => self.based_on().status(entity, status),
        }
    }

    fn velocity(&self, entity: i32, motion: Vec3) -> Bytes {
        const FASTEST: f64 = 0.9;
        const UNITS: f64 = 32000.0;

        let axes = [motion.x, motion.y, motion.z].map(|speed| (speed.clamp(-FASTEST, FASTEST) * UNITS) as i16);
        let writer = PacketWriter::new(0x12).i32(entity);

        writer.each(&axes, |writer, speed| writer.i16(*speed)).finish()
    }
}

pub static VERSION: Version = Version {
    name: "a1.2.3_04",
    also: &[
        "a1.2.3_05",
        "a1.2.3_02",
        "a1.2.3_01",
        "a1.2.3",
        "alpha 1.2.3_04",
        "alpha 1.2.3_05",
        "alpha 1.2.3_02",
        "alpha 1.2.3_01",
        "alpha 1.2.3",
    ],
    protocol: 5,
    api: "a1.2.3_04",
    wire: &Packets,
    data: a1_2_6::DATA,
    rules: RULES,
};
