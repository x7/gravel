use crate::net::codec::{BadPacket, Decoded, PacketReader};
use crate::net::serverbound::{EntityUse, Serverbound, finish_move, read_place, read_shared};
use crate::world::position::Vec3;

fn read_move(packet: &mut PacketReader, has_pos: bool, has_look: bool) -> Decoded<Serverbound> {
    let pos = match has_pos {
        true => Some(Vec3::new(packet.f64()?, packet.f64()?, packet.f64()?)),
        false => None,
    };

    finish_move(packet, pos, has_look)
}

fn read_use(packet: &mut PacketReader) -> Decoded<Serverbound> {
    let target = packet.varint()?;
    let action = match packet.varint()? {
        0 => EntityUse::Interact,
        1 => EntityUse::Attack,
        2 => {
            let [x, y, z] = [packet.f32()?, packet.f32()?, packet.f32()?];
            EntityUse::InteractAt(Vec3::new(x as f64, y as f64, z as f64))
        }
        _ => return Err(BadPacket("unknown entity action")),
    };

    Ok(Serverbound::UseEntity { target, action })
}

fn read_sign(packet: &mut PacketReader) -> Decoded<Serverbound> {
    let pos = packet.position()?;
    let mut lines = [const { String::new() }; 4];
    for line in &mut lines {
        *line = packet.string(384)?;
    }

    Ok(Serverbound::Sign { pos, lines })
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    let mut packet = PacketReader::new(data);
    let packet = &mut packet;
    let ret = match packet.varint()? {
        0x00 => Serverbound::KeepAlive(packet.varint()?),
        0x02 => read_use(packet)?,
        0x03 => read_move(packet, false, false)?,
        0x04 => read_move(packet, true, false)?,
        0x05 => read_move(packet, false, true)?,
        0x06 => read_move(packet, true, true)?,
        0x07 => Serverbound::Dig {
            status: packet.i8()?,
            pos: packet.position()?,
            face: packet.i8()?,
        },
        0x08 => {
            let pos = packet.position()?;
            read_place(packet, pos)?
        }
        0x0b => {
            packet.varint()?;
            Serverbound::EntityAction {
                action: packet.varint()?,
                strength: packet.varint()?,
            }
        }
        0x0c => {
            let (sideways, forward, flags) = (packet.f32()?, packet.f32()?, packet.u8()?);
            Serverbound::Steer {
                sideways,
                forward,
                leave: flags & 2 != 0,
            }
        }
        0x12 => read_sign(packet)?,
        0x15 => {
            let locale = packet.string(16)?;
            let view_distance = packet.i8()?;
            packet.i8()?;
            packet.bool()?;
            Serverbound::Settings {
                locale,
                view_distance,
                skin: packet.u8()?,
            }
        }
        0x16 => Serverbound::ClientCommand(packet.varint()?),
        0x17 => Serverbound::PluginMessage {
            channel: packet.string(20)?,
            data: packet.rest().to_vec(),
        },
        0x18 => {
            let (high, low) = (packet.u64()?, packet.u64()?);
            Serverbound::Spectate((high as u128) << 64 | low as u128)
        }
        0x19 => {
            packet.string(40)?;
            Serverbound::PackStatus(packet.varint()?)
        }
        id => read_shared(id, packet)?,
    };

    Ok(ret)
}
