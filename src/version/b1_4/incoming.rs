use crate::net::codec::Decoded;
use crate::net::serverbound::Serverbound;
use crate::version::b1_5::incoming as newer;
use crate::version::v1_6_4::incoming::{self as six, Part};

const LOGIN: u8 = 0x01;
const HANDSHAKE: u8 = 0x02;
const CHAT: u8 = 0x03;
const CLICK: u8 = 0x66;
const SIGN: u8 = 0x82;
const LEAVE: u8 = 0xff;
const TEXT: Part = Part::Blob;

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        LOGIN => Ok(&[Part::Fixed(4), TEXT, TEXT, Part::Fixed(9)]),
        HANDSHAKE | CHAT | LEAVE => Ok(&[TEXT]),
        CLICK => Ok(&[Part::Fixed(6), Part::Item]),
        SIGN => Ok(&[Part::Fixed(10), TEXT, TEXT, TEXT, TEXT]),
        _ => newer::parts(id),
    }
}

pub fn measure(data: &[u8]) -> Decoded<Option<usize>> {
    six::measure(data, parts)
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    const SHIFT_AT: usize = 7;

    match data.first() {
        Some(&CLICK) => newer::read(&[&data[..SHIFT_AT], &[0], &data[SHIFT_AT..]].concat()),
        _ => newer::read(data),
    }
}
