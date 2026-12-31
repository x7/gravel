use crate::net::codec::Decoded;
use crate::net::serverbound::Serverbound;
use crate::version::v1_5_2::incoming as five;
use crate::version::v1_6_4::incoming::{self as six, Part};

const SETTINGS: u8 = 0xcc;

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        SETTINGS => Ok(&[Part::Text, Part::Fixed(3)]),
        _ => five::parts(id),
    }
}

pub fn measure(data: &[u8]) -> Decoded<Option<usize>> {
    six::measure(data, parts)
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    const SHOWS_CAPE: u8 = 1;

    match data.first() {
        Some(&SETTINGS) => five::read(&[data, &[SHOWS_CAPE]].concat()),
        _ => five::read(data),
    }
}
