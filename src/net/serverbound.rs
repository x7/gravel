use super::codec::{BadPacket, Decoded, PacketReader};
use crate::item::{ItemStack, Slot};
use crate::nbt::Compound;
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
    Ride {
        push: [f64; 2],
        look: Option<(f32, f32)>,
    },
    Dig {
        status: i8,
        pos: BlockPos,
        face: i8,
    },
    Place(Placement),
    PlaceItem {
        item: i16,
        placement: Placement,
    },
    HeldSlot(i16),
    HeldItem(i16),
    Pockets {
        part: i32,
        items: Vec<Slot>,
    },
    Throw {
        stack: ItemStack,
        spot: Vec3,
        motion: Vec3,
    },
    BlockData {
        pos: BlockPos,
        data: Compound,
    },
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
    Leave,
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
