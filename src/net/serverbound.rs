use super::codec::{BadPacket, Decoded, PacketReader};
use crate::item::Slot;
use crate::world::position::{BlockPos, Vec3};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EntityUse {
    Interact,
    Attack,
    InteractAt(Vec3),
}

#[derive(Debug)]
pub struct Click {
    pub window: u8,
    pub slot: i16,
    pub button: i8,
    pub action: i16,
    pub mode: i8,
    pub item: Slot,
}

#[derive(Debug)]
pub struct Placement {
    pub pos: BlockPos,
    pub face: i8,
    pub cursor: [f32; 3],
}

#[derive(Debug)]
pub enum Serverbound {
    KeepAlive(i32),
    Chat(String),
    UseEntity {
        target: i32,
        action: EntityUse,
    },
    Move {
        pos: Option<Vec3>,
        look: Option<(f32, f32)>,
        on_ground: bool,
    },
    Dig {
        status: i8,
        pos: BlockPos,
        face: i8,
    },
    Place(Placement),
    HeldSlot(i16),
    Swing,
    EntityAction {
        action: i32,
        strength: i32,
    },
    Steer {
        sideways: f32,
        forward: f32,
        leave: bool,
    },
    CloseWindow,
    Click(Click),
    ConfirmClick {
        action: i16,
    },
    Creative {
        slot: i16,
        item: Slot,
    },
    Enchant {
        window: i8,
        option: i8,
    },
    Sign {
        pos: BlockPos,
        lines: [String; 4],
    },
    Abilities {
        flags: i8,
    },
    TabComplete {
        text: String,
    },
    Settings {
        locale: String,
        view_distance: i8,
        skin: u8,
    },
    ClientCommand(i32),
    PluginMessage {
        channel: String,
        data: Vec<u8>,
    },
    Spectate(u128),
    PackStatus(i32),
}

pub fn finish_move(packet: &mut PacketReader, pos: Option<Vec3>, has_look: bool) -> Decoded<Serverbound> {
    let look = match has_look {
        true => Some((packet.f32()?, packet.f32()?)),
        false => None,
    };

    Ok(Serverbound::Move {
        pos,
        look,
        on_ground: packet.bool()?,
    })
}

pub fn read_place(packet: &mut PacketReader, pos: BlockPos) -> Decoded<Serverbound> {
    let face = packet.i8()?;
    packet.slot()?;
    let mut cursor = [0.0; 3];
    for value in &mut cursor {
        *value = packet.u8()? as f32 / 16.0;
    }

    Ok(Serverbound::Place(Placement { pos, face, cursor }))
}

pub fn read_shared(id: i32, packet: &mut PacketReader) -> Decoded<Serverbound> {
    let ret = match id {
        0x01 => Serverbound::Chat(packet.string(100)?),
        0x09 => Serverbound::HeldSlot(packet.i16()?),
        0x0a => Serverbound::Swing,
        0x0d => Serverbound::CloseWindow,
        0x0e => Serverbound::Click(Click {
            window: packet.u8()?,
            slot: packet.i16()?,
            button: packet.i8()?,
            action: packet.i16()?,
            mode: packet.i8()?,
            item: packet.slot()?,
        }),
        0x0f => {
            packet.i8()?;
            Serverbound::ConfirmClick { action: packet.i16()? }
        }
        0x10 => Serverbound::Creative {
            slot: packet.i16()?,
            item: packet.slot()?,
        },
        0x11 => Serverbound::Enchant {
            window: packet.i8()?,
            option: packet.i8()?,
        },
        0x13 => Serverbound::Abilities { flags: packet.i8()? },
        0x14 => Serverbound::TabComplete {
            text: packet.string(32767)?,
        },
        _ => return Err(BadPacket("unknown packet")),
    };

    Ok(ret)
}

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
