use crate::net::codec::{BadPacket, Decoded, PacketReader};
use crate::net::serverbound::{EntityUse, Serverbound};
use crate::version::{v1_7_10, wire};

pub enum Part {
    Fixed(usize),
    Text,
    Item,
    PlainItem,
    Blob,
    PlainItems,
}

use Part::{Blob, Fixed, Item, PlainItem, PlainItems, Text};

const NAMES: [(u8, i32); 19] = [
    (0x00, 0x00),
    (0x03, 0x01),
    (0x0a, 0x03),
    (0x0b, 0x04),
    (0x0c, 0x05),
    (0x0d, 0x06),
    (0x0e, 0x07),
    (0x0f, 0x08),
    (0x10, 0x09),
    (0x12, 0x0a),
    (0x13, 0x0b),
    (0x1b, 0x0c),
    (0x65, 0x0d),
    (0x66, 0x0e),
    (0x6a, 0x0f),
    (0x6b, 0x10),
    (0x6c, 0x11),
    (0x82, 0x12),
    (0xca, 0x13),
];

pub fn parts(id: u8) -> Decoded<&'static [Part]> {
    let ret: &[Part] = match id {
        0x00 => &[Fixed(4)],
        0x02 => &[Fixed(1), Text, Text, Fixed(4)],
        0x03 | 0xcb | 0xff => &[Text],
        0x07 | 0xca => &[Fixed(9)],
        0x0a | 0x65 | 0xcd => &[Fixed(1)],
        0x0b => &[Fixed(33)],
        0x0c | 0x13 => &[Fixed(9)],
        0x0d => &[Fixed(41)],
        0x0e => &[Fixed(11)],
        0x0f => &[Fixed(10), Item, Fixed(3)],
        0x10 | 0x6c => &[Fixed(2)],
        0x12 => &[Fixed(5)],
        0x1b => &[Fixed(10)],
        0x66 => &[Fixed(7), Item],
        0x6a => &[Fixed(4)],
        0x6b => &[Fixed(2), Item],
        0x82 => &[Fixed(10), Text, Text, Text, Text],
        0xcc => &[Text, Fixed(4)],
        0xfa => &[Text, Blob],
        0xfc => &[Blob, Blob],
        _ => return Err(BadPacket("unknown packet")),
    };

    Ok(ret)
}

fn field_at(data: &[u8], pos: usize) -> Option<i16> {
    let bytes = data.get(pos..pos + 2)?;

    Some(i16::from_be_bytes(bytes.try_into().unwrap()))
}

fn item_end(data: &[u8], pos: usize) -> Option<usize> {
    const TAG: usize = 5;

    let id = field_at(data, pos)?;
    if id < 0 {
        return Some(pos + 2);
    }

    if !wire().tags_item(id) {
        return Some(pos + TAG);
    }

    let tag = field_at(data, pos + TAG)?.max(0) as usize;

    Some(pos + TAG + 2 + tag)
}

fn plain_item_end(data: &[u8], pos: usize) -> Option<usize> {
    const LEN: [usize; 2] = [4, 2];

    Some(pos + LEN[(field_at(data, pos)? < 0) as usize])
}

fn plain_items_end(data: &[u8], pos: usize) -> Option<usize> {
    const LEN: [usize; 2] = [5, 2];

    (0..field_at(data, pos)?).try_fold(pos + 2, |pos, _| Some(pos + LEN[(field_at(data, pos)? < 0) as usize]))
}

fn part_end(data: &[u8], pos: usize, part: &Part) -> Option<usize> {
    let len = |size: usize| Some(pos + 2 + field_at(data, pos)?.max(0) as usize * size);

    match part {
        Fixed(size) => Some(pos + size),
        Text => len(2),
        Blob => len(1),
        Item => item_end(data, pos),
        PlainItem => plain_item_end(data, pos),
        PlainItems => plain_items_end(data, pos),
    }
}

pub fn measure(data: &[u8], parts: fn(u8) -> Decoded<&'static [Part]>) -> Decoded<Option<usize>> {
    let Some(id) = data.first() else {
        return Ok(None);
    };

    let end = parts(*id)?.iter().try_fold(1, |pos, part| part_end(data, pos, part));

    Ok(end.filter(|end| *end <= data.len()))
}

fn read_use(packet: &mut PacketReader) -> Decoded<Serverbound> {
    packet.i32()?;
    let target = packet.i32()?;
    let action = [EntityUse::Interact, EntityUse::Attack][packet.bool()? as usize];

    Ok(Serverbound::UseEntity { target, action })
}

fn read_settings(packet: &mut PacketReader) -> Decoded<Serverbound> {
    const ALL_BUT_CAPE: u8 = 0x7e;

    let (locale, distance) = (packet.string(16)?, packet.i8()?);
    let (_chat, _difficulty) = (packet.i8()?, packet.i8()?);

    Ok(Serverbound::Settings {
        locale,
        view_distance: [16, 8, 4, 2][distance as usize & 3],
        skin: ALL_BUT_CAPE | packet.bool()? as u8,
    })
}

fn read_message(packet: &mut PacketReader) -> Decoded<Serverbound> {
    const BLOCK: u8 = 0;

    let mut ret = v1_7_10::incoming::read_packet(0x17, packet)?;
    if let Serverbound::PluginMessage { channel, data } = &mut ret
        && channel == "MC|AdvCdm"
    {
        data.insert(0, BLOCK);
    }

    Ok(ret)
}

pub fn read(data: &[u8]) -> Decoded<Serverbound> {
    let mut packet = PacketReader::new(data);
    let packet = &mut packet;
    let id = packet.u8()?;
    if let Some((_, known)) = NAMES.iter().find(|(old, _)| *old == id) {
        return v1_7_10::incoming::read_packet(*known, packet);
    }

    let ret = match id {
        0x07 => read_use(packet)?,
        0xcb => Serverbound::TabComplete {
            text: packet.string(32767)?,
        },
        0xcc => read_settings(packet)?,
        0xcd => Serverbound::ClientCommand(packet.i8()? as i32 - 1),
        0xfa => read_message(packet)?,
        0xff => Serverbound::Leave,
        _ => return Err(BadPacket("unknown packet")),
    };

    Ok(ret)
}
