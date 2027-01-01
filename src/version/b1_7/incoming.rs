use crate::net::codec::{BadPacket, Decoded};
use crate::net::serverbound::Serverbound;
use crate::version::b1_8::incoming as newer;
use crate::version::v1_6_4::incoming::{self as six, Part};

const KEEP_ALIVE: u8 = 0x00;
const LOGIN: u8 = 0x01;
const RESPAWN: u8 = 0x09;
const CREATIVE: u8 = 0x6b;
const PING: u8 = 0xfe;

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        KEEP_ALIVE => Ok(&[]),
        LOGIN => Ok(&[Part::Fixed(4), Part::Text, Part::Fixed(9)]),
        RESPAWN => Ok(&[Part::Fixed(1)]),
        CREATIVE | PING => Err(BadPacket("unknown packet")),
        _ => newer::parts(id),
    }
}

pub fn measure(data: &[u8]) -> Decoded<Option<usize>> {
    six::measure(data, parts)
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    match data.first() {
        Some(&KEEP_ALIVE) => Ok(Serverbound::KeepAlive(0)),
        _ => newer::read(data),
    }
}
