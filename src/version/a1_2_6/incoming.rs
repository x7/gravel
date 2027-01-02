use crate::item::ItemStack;
use crate::net::codec::{BadPacket, Decoded, PacketReader};
use crate::net::serverbound::{Placement, Serverbound};
use crate::version::b1_1::incoming as newer;
use crate::version::v1_6_4::incoming::{self as six, Part};
use crate::version::wire;
use crate::world::position::{BlockPos, Vec3};

const POCKETS: u8 = 0x05;
const PLACE: u8 = 0x0f;
const HOLD: u8 = 0x10;
const THROW: u8 = 0x15;
const BLOCK_DATA: u8 = 0x3b;

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    match id {
        POCKETS => Ok(&[Part::Fixed(4), Part::PlainItems]),
        PLACE => Ok(&[Part::Fixed(12)]),
        HOLD => Ok(&[Part::Fixed(6)]),
        THROW => Ok(&[Part::Fixed(22)]),
        BLOCK_DATA => Ok(&[Part::Fixed(10), Part::Blob]),
        0x65.. if id != 0xff => Err(BadPacket("unknown packet")),
        _ => newer::parts(id),
    }
}

pub fn measure(data: &[u8]) -> Decoded<Option<usize>> {
    six::measure(data, parts)
}

fn read_pockets(packet: &mut PacketReader) -> Decoded<Serverbound> {
    let (part, count) = (packet.i32()?, packet.i16()?);
    let items = (0..count).map(|_| packet.slot()).collect::<Decoded<_>>()?;

    Ok(Serverbound::Pockets { part, items })
}

fn read_place(packet: &mut PacketReader) -> Decoded<Serverbound> {
    let item = packet.i16()?;
    let pos = BlockPos::new(packet.i32()?, packet.u8()? as i32, packet.i32()?);
    let placement = Placement {
        pos,
        face: packet.i8()?,
        cursor: [0.0; 3],
    };

    Ok(Serverbound::PlaceItem { item, placement })
}

fn read_throw(packet: &mut PacketReader) -> Decoded<Serverbound> {
    const STEPS: f64 = 32.0;
    const SPEEDS: f64 = 128.0;

    packet.i32()?;
    let stack = ItemStack::new(packet.i16()?, packet.i8()?.max(0) as u8, 0);
    let [x, y, z] = [packet.i32()?, packet.i32()?, packet.i32()?].map(|axis| axis as f64 / STEPS);
    let [east, up, south] = [packet.i8()?, packet.i8()?, packet.i8()?].map(|axis| axis as f64 / SPEEDS);

    Ok(Serverbound::Throw {
        stack,
        spot: Vec3::new(x, y, z),
        motion: Vec3::new(east, up, south),
    })
}

fn read_block_data(packet: &mut PacketReader) -> Decoded<Serverbound> {
    let pos = BlockPos::new(packet.i32()?, packet.i16()? as i32, packet.i32()?);
    let data = wire().read_tag(&mut packet.rest()).map_err(|_| BadPacket("block has broken nbt"))?;

    Ok(Serverbound::BlockData {
        pos,
        data: data.unwrap_or_default(),
    })
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    let mut packet = PacketReader::new(&data[1..]);
    match data[0] {
        POCKETS => read_pockets(&mut packet),
        PLACE => read_place(&mut packet),
        HOLD => {
            packet.i32()?;
            Ok(Serverbound::HeldItem(packet.i16()?))
        }
        THROW => read_throw(&mut packet),
        BLOCK_DATA => read_block_data(&mut packet),
        _ => newer::read(data),
    }
}
