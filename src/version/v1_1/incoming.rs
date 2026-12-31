use crate::net::codec::Decoded;
use crate::net::serverbound::Serverbound;
use crate::version::v1_2_5::incoming as newer;
use crate::version::v1_6_4::incoming::{self as six, Part};

const LOGIN: u8 = 0x01;
const RESPAWN: u8 = 0x09;

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        LOGIN => Ok(&[Part::Fixed(4), Part::Text, Part::Fixed(8), Part::Text, Part::Fixed(8)]),
        RESPAWN => Ok(&[Part::Fixed(13), Part::Text]),
        _ => newer::parts(id),
    }
}

pub fn measure(data: &[u8]) -> Decoded<Option<usize>> {
    six::measure(data, parts)
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    newer::read(data)
}
