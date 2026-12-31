use crate::net::codec::{Decoded, PacketReader};
use crate::net::serverbound::Serverbound;
use crate::version::v1_3_2::incoming as newer;
use crate::version::v1_6_4::incoming::{self as six, Part};

const LOGIN: u8 = 0x01;
const HANDSHAKE: u8 = 0x02;
const RESPAWN: u8 = 0x09;
const PLACE: u8 = 0x0f;
const ABILITIES: u8 = 0xca;

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        LOGIN => Ok(&[Part::Fixed(4), Part::Text, Part::Text, Part::Fixed(11)]),
        HANDSHAKE => Ok(&[Part::Text]),
        RESPAWN => Ok(&[Part::Fixed(8), Part::Text]),
        PLACE => Ok(&[Part::Fixed(10), Part::Item]),
        ABILITIES => Ok(&[Part::Fixed(4)]),
        _ => newer::parts(id),
    }
}

pub fn measure(data: &[u8]) -> Decoded<Option<usize>> {
    six::measure(data, parts)
}

fn read_abilities(packet: &mut PacketReader) -> Decoded<Serverbound> {
    let flags = [packet.bool()?, packet.bool()?, packet.bool()?, packet.bool()?];

    Ok(Serverbound::Abilities {
        flags: flags.iter().rev().fold(0, |sum, flag| sum << 1 | *flag as i8),
    })
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    const MIDDLE: [u8; 3] = [8; 3];
    const BACK_TO_LIFE: i32 = 0;

    match data.first() {
        Some(&RESPAWN) => Ok(Serverbound::ClientCommand(BACK_TO_LIFE)),
        Some(&PLACE) => newer::read(&[data, &MIDDLE].concat()),
        Some(&ABILITIES) => read_abilities(&mut PacketReader::new(&data[1..])),
        _ => newer::read(data),
    }
}
