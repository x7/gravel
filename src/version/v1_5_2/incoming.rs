use crate::net::codec::{Decoded, PacketReader};
use crate::net::serverbound::Serverbound;
use crate::version::v1_6_4::incoming::{self as newer, Part};
use crate::version::v1_7_10::incoming::RIDING;

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        0x13 => Ok(&[Part::Fixed(5)]),
        0xca => Ok(&[Part::Fixed(3)]),
        _ => newer::parts(id),
    }
}

pub fn measure(data: &[u8]) -> Decoded<Option<usize>> {
    newer::measure(data, parts)
}

fn read_ride(packet: &mut PacketReader, has_look: bool) -> Decoded<Option<Serverbound>> {
    let (x, feet, _, z) = (packet.f64()?, packet.f64()?, packet.f64()?, packet.f64()?);
    if feet != RIDING {
        return Ok(None);
    }

    let look = match has_look {
        true => Some((packet.f32()?, packet.f32()?)),
        false => None,
    };

    Ok(Some(Serverbound::Ride { push: [x, z], look }))
}

fn read_action(packet: &mut PacketReader) -> Decoded<Serverbound> {
    packet.i32()?;

    Ok(Serverbound::EntityAction {
        action: packet.i8()? as i32 - 1,
        strength: 0,
    })
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    let mut packet = PacketReader::new(data);
    let id = packet.u8()?;
    let ret = match id {
        0x0b | 0x0d => read_ride(&mut packet, id == 0x0d)?,
        0x13 => Some(read_action(&mut packet)?),
        _ => None,
    };

    ret.map_or_else(|| newer::read(data), Ok)
}
