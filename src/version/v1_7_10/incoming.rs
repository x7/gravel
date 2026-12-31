use crate::net::codec::{BadPacket, Decoded, PacketReader};
use crate::net::serverbound::{EntityUse, Serverbound, finish_move, read_place, read_shared};
use crate::text;
use crate::version::wire;
use crate::world::position::{BlockPos, Vec3};

pub const RIDING: f64 = -999.0;

fn read_block(packet: &mut PacketReader) -> Decoded<BlockPos> {
    Ok(BlockPos::new(packet.i32()?, packet.u8()? as i32, packet.i32()?))
}

fn read_spot(packet: &mut PacketReader) -> Decoded<Option<Vec3>> {
    let (x, feet, _, z) = (packet.f64()?, packet.f64()?, packet.f64()?, packet.f64()?);

    Ok(Some(Vec3::new(x, feet, z)).filter(|spot| spot.y != RIDING))
}

fn read_move(packet: &mut PacketReader, has_pos: bool, has_look: bool) -> Decoded<Serverbound> {
    let pos = match has_pos {
        true => read_spot(packet)?,
        false => None,
    };

    finish_move(packet, pos, has_look)
}

fn read_use(packet: &mut PacketReader) -> Decoded<Serverbound> {
    let target = packet.i32()?;
    let action = match packet.i8()? {
        0 => EntityUse::Interact,
        1 => EntityUse::Attack,
        _ => return Err(BadPacket("unknown entity action")),
    };

    Ok(Serverbound::UseEntity { target, action })
}

fn read_sign(packet: &mut PacketReader) -> Decoded<Serverbound> {
    let pos = BlockPos::new(packet.i32()?, packet.i16()? as i32, packet.i32()?);
    let mut lines = [const { String::new() }; 4];
    for line in &mut lines {
        *line = text::json(&packet.string(15)?.replace('§', ""));
    }

    Ok(Serverbound::Sign { pos, lines })
}

fn read_settings(packet: &mut PacketReader) -> Decoded<Serverbound> {
    const ALL_BUT_CAPE: u8 = 0x7e;

    let (locale, view_distance) = (packet.string(16)?, packet.i8()?);
    let (_chat, _colors, _difficulty) = (packet.i8()?, packet.bool()?, packet.i8()?);
    let cape = packet.bool()?;

    Ok(Serverbound::Settings {
        locale,
        view_distance,
        skin: ALL_BUT_CAPE | cape as u8,
    })
}

fn read_message(packet: &mut PacketReader) -> Decoded<Serverbound> {
    const TRACKED: u8 = 1;

    let channel = packet.string(20)?;
    let len = packet.i16()?.max(0) as usize;
    let mut data = packet.bytes(len)?.to_vec();
    match channel.as_str() {
        "MC|ItemName" => {
            let name = String::from_utf8_lossy(&data).into_owned();
            data.clear();
            wire().write_text(&mut data, &name);
        }
        "MC|AdvCdm" => data.push(TRACKED),
        _ => {}
    }

    Ok(Serverbound::PluginMessage { channel, data })
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    let mut packet = PacketReader::new(data);
    let id = packet.u8()? as i32;

    read_packet(id, &mut packet)
}

pub fn read_packet(id: i32, packet: &mut PacketReader) -> Decoded<Serverbound> {
    let ret = match id {
        0x00 => Serverbound::KeepAlive(packet.i32()?),
        0x02 => read_use(packet)?,
        0x03 => read_move(packet, false, false)?,
        0x04 => read_move(packet, true, false)?,
        0x05 => read_move(packet, false, true)?,
        0x06 => read_move(packet, true, true)?,
        0x07 => Serverbound::Dig {
            status: packet.i8()?,
            pos: read_block(packet)?,
            face: packet.i8()?,
        },
        0x08 => {
            let pos = read_block(packet)?;
            read_place(packet, pos)?
        }
        0x0b => {
            packet.i32()?;
            Serverbound::EntityAction {
                action: packet.i8()? as i32 - 1,
                strength: packet.i32()?,
            }
        }
        0x0c => {
            let (sideways, forward, _) = (packet.f32()?, packet.f32()?, packet.bool()?);
            Serverbound::Steer {
                sideways,
                forward,
                leave: packet.bool()?,
            }
        }
        0x12 => read_sign(packet)?,
        0x15 => read_settings(packet)?,
        0x16 => Serverbound::ClientCommand(packet.i8()? as i32),
        0x17 => read_message(packet)?,
        id => read_shared(id, packet)?,
    };

    Ok(ret)
}
