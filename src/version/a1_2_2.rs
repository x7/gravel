use bytes::Bytes;

use super::{Primal, Rules, Version, a1_2_3, a1_2_6, signal};
use crate::net::codec::{BadPacket, Decoded};
use crate::net::packets::Wire;
use crate::net::serverbound::Serverbound;
use crate::version::a1_2_3::Packets as Newer;
use crate::version::v1_6_4::incoming::{self as six, Part};

const USE: u8 = 0x07;
const RESPAWN: u8 = 0x09;

pub const RULES: Rules = Rules {
    primal: Primal {
        nobody_gets_hurt: true,
        state_signals: &[signal(4, 2, 3)],
        ..a1_2_3::RULES.primal
    },
    ..a1_2_3::RULES
};

fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        USE => Ok(&[Part::Fixed(8)]),
        RESPAWN => Err(BadPacket("unknown packet")),
        _ => a1_2_6::incoming::parts(id),
    }
}

pub struct Packets;

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer
    }

    fn split(&self, data: &[u8]) -> Decoded<Option<(usize, usize)>> {
        Ok(six::measure(data, parts)?.map(|len| (0, len)))
    }

    fn read(&self, data: &[u8]) -> Decoded<Serverbound> {
        const CLICK: u8 = 0;

        match data[0] {
            USE => self.based_on().read(&[data, &[CLICK]].concat()),
            _ => self.based_on().read(data),
        }
    }

    fn health(&self, _health: f32, _food: i32, _saturation: f32) -> Bytes {
        Bytes::new()
    }

    fn respawn(&self, _dimension: i32, _difficulty: u8, _mode: u8, _level_type: &str, _seed: i64) -> Bytes {
        Bytes::new()
    }

    fn status(&self, _entity: i32, _status: i8) -> Bytes {
        Bytes::new()
    }
}

pub static VERSION: Version = Version {
    name: "a1.2.2",
    also: &["a1.2.2b", "a1.2.2a", "alpha 1.2.2"],
    protocol: 4,
    api: "a1.2.2",
    wire: &Packets,
    data: a1_2_6::DATA,
    rules: RULES,
};
