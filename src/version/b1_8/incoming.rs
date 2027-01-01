use crate::net::codec::{BadPacket, Decoded};
use crate::net::serverbound::Serverbound;
use crate::version::v1_0::incoming as newer;
use crate::version::v1_1::incoming::read as read_newer;
use crate::version::v1_6_4::incoming::{self as six, Part};

const CREATIVE: u8 = 0x6b;
const ENCHANT: u8 = 0x6c;

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        CREATIVE => Ok(&[Part::Fixed(8)]),
        ENCHANT => Err(BadPacket("unknown packet")),
        _ => newer::parts(id),
    }
}

pub fn measure(data: &[u8]) -> Decoded<Option<usize>> {
    six::measure(data, parts)
}

fn read_creative(data: &[u8]) -> Decoded<Serverbound> {
    const ID_END: usize = 5;

    let (start, amounts) = data.split_at(ID_END);
    if start[3] & 0x80 != 0 {
        return read_newer(start);
    }

    read_newer(&[start, &amounts[1..]].concat())
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    match data.first() {
        Some(&CREATIVE) => read_creative(data),
        _ => read_newer(data),
    }
}
