use crate::net::codec::Decoded;
use crate::net::serverbound::Serverbound;
use crate::version::b1_7::incoming as newer;
use crate::version::v1_6_4::incoming::{self as six, Part};

const RESPAWN: u8 = 0x09;

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        RESPAWN => Ok(&[]),
        _ => newer::parts(id),
    }
}

pub fn measure(data: &[u8]) -> Decoded<Option<usize>> {
    six::measure(data, parts)
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    newer::read(data)
}
