use crate::net::codec::{BadPacket, Decoded};
use crate::net::serverbound::Serverbound;
use crate::version::b1_4::incoming as newer;
use crate::version::v1_6_4::incoming::{self as six, Part};

const PLACE: u8 = 0x0f;
const ANIMATION: u8 = 0x12;
const ACTION: u8 = 0x13;
const CLICK: u8 = 0x66;
const CROUCH: u8 = 104;
const STAND_UP: u8 = 105;

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        PLACE => Ok(&[Part::Fixed(10), Part::PlainItem]),
        CLICK => Ok(&[Part::Fixed(6), Part::PlainItem]),
        ACTION => Err(BadPacket("unknown packet")),
        _ => newer::parts(id),
    }
}

pub fn measure(data: &[u8]) -> Decoded<Option<usize>> {
    six::measure(data, parts)
}

fn widen_damage(data: &[u8], item: usize) -> Vec<u8> {
    const DAMAGE: usize = 3;

    let Some(damage) = data.get(item + DAMAGE) else {
        return data.to_vec();
    };

    [&data[..item + DAMAGE], &(*damage as i8 as i16).to_be_bytes()].concat()
}

fn crouch(action: i32) -> Decoded<Serverbound> {
    Ok(Serverbound::EntityAction { action, strength: 0 })
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    match (data[0], data.last()) {
        (PLACE, _) => newer::read(&widen_damage(data, 11)),
        (CLICK, _) => newer::read(&widen_damage(data, 7)),
        (ANIMATION, Some(&CROUCH)) => crouch(0),
        (ANIMATION, Some(&STAND_UP)) => crouch(1),
        _ => newer::read(data),
    }
}
