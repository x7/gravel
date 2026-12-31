use std::sync::Arc;

use bytes::Bytes;

use crate::item::{ItemStack, Slot};
use crate::nbt;
use crate::version::wire;
use crate::world::position::BlockPos;

#[derive(Debug)]
pub struct BadPacket(pub &'static str);

pub type Decoded<T> = Result<T, BadPacket>;

pub struct PacketReader<'a> {
    data: &'a [u8],
}

impl<'a> PacketReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        PacketReader { data }
    }

    pub fn bytes(&mut self, len: usize) -> Decoded<&'a [u8]> {
        if self.data.len() < len {
            return Err(BadPacket("packet ended too early"));
        }

        let (head, tail) = self.data.split_at(len);
        self.data = tail;

        Ok(head)
    }

    pub fn rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.data)
    }

    fn array<const N: usize>(&mut self) -> Decoded<[u8; N]> {
        Ok(self.bytes(N)?.try_into().unwrap())
    }

    pub fn u8(&mut self) -> Decoded<u8> {
        Ok(self.bytes(1)?[0])
    }

    pub fn i8(&mut self) -> Decoded<i8> {
        Ok(self.u8()? as i8)
    }

    pub fn bool(&mut self) -> Decoded<bool> {
        Ok(self.u8()? != 0)
    }

    pub fn u16(&mut self) -> Decoded<u16> {
        Ok(u16::from_be_bytes(self.array()?))
    }

    pub fn i16(&mut self) -> Decoded<i16> {
        Ok(i16::from_be_bytes(self.array()?))
    }

    pub fn i32(&mut self) -> Decoded<i32> {
        Ok(i32::from_be_bytes(self.array()?))
    }

    pub fn i64(&mut self) -> Decoded<i64> {
        Ok(i64::from_be_bytes(self.array()?))
    }

    pub fn u64(&mut self) -> Decoded<u64> {
        Ok(u64::from_be_bytes(self.array()?))
    }

    pub fn f32(&mut self) -> Decoded<f32> {
        let value = f32::from_be_bytes(self.array()?);
        if !value.is_finite() {
            return Err(BadPacket("number is not finite"));
        }

        Ok(value)
    }

    pub fn f64(&mut self) -> Decoded<f64> {
        let value = f64::from_be_bytes(self.array()?);
        if !value.is_finite() {
            return Err(BadPacket("number is not finite"));
        }

        Ok(value)
    }

    pub fn varint(&mut self) -> Decoded<i32> {
        let mut ret = 0u32;
        for shift in (0..35).step_by(7) {
            let byte = self.u8()?;
            ret |= ((byte & 0x7f) as u32) << shift;
            if byte & 0x80 == 0 {
                return Ok(ret as i32);
            }
        }

        Err(BadPacket("varint is too long"))
    }

    pub fn byte_array(&mut self, max: usize) -> Decoded<&'a [u8]> {
        let len = self.varint()?;
        if len < 0 || len as usize > max {
            return Err(BadPacket("array is too long"));
        }

        self.bytes(len as usize)
    }

    pub fn string(&mut self, max_chars: usize) -> Decoded<String> {
        let text = wire().read_text(self, max_chars)?;
        if text.chars().count() > max_chars {
            return Err(BadPacket("string is too long"));
        }

        Ok(text)
    }

    pub fn position(&mut self) -> Decoded<BlockPos> {
        let packed = self.i64()?;

        Ok(BlockPos {
            x: (packed >> 38) as i32,
            y: (packed << 26 >> 52) as i32,
            z: (packed << 38 >> 38) as i32,
        })
    }

    pub fn slot(&mut self) -> Decoded<Slot> {
        let id = self.i16()?;
        if id < 0 {
            return Ok(None);
        }

        let count = self.i8()?;
        let damage = self.i16()?;
        let mut stack = ItemStack::new(id, count.max(0) as u8, damage);
        if !wire().tags_item(id) {
            return Ok(Some(stack));
        }

        let tag = wire().read_tag(&mut self.data).map_err(|_| BadPacket("item has broken nbt"))?;
        stack.tag = tag.map(Arc::new);

        Ok(Some(stack))
    }
}

pub struct PacketWriter {
    data: Vec<u8>,
}

macro_rules! write_numbers {
    ($($name:ident: $kind:ty),* $(,)?) => {
        $(pub fn $name(mut self, value: $kind) -> Self {
            self.data.extend(value.to_be_bytes());
            self
        })*
    };
}

impl PacketWriter {
    pub fn new(id: i32) -> Self {
        PacketWriter {
            data: vec![wire().packet_id(id)],
        }
    }

    write_numbers! {
        u8: u8,
        i8: i8,
        u16: u16,
        i16: i16,
        i32: i32,
        i64: i64,
        f32: f32,
        f64: f64,
        uuid: u128,
    }

    pub fn bool(self, value: bool) -> Self {
        self.u8(value as u8)
    }

    pub fn varint(mut self, value: i32) -> Self {
        wire().write_number(&mut self.data, value);

        self
    }

    pub fn varlong(mut self, value: i64) -> Self {
        let mut rest = value as u64;
        while rest >= 0x80 {
            self.data.push(rest as u8 | 0x80);
            rest >>= 7;
        }

        self.data.push(rest as u8);

        self
    }

    pub fn string(mut self, text: &str) -> Self {
        wire().write_text(&mut self.data, text);

        self
    }

    pub fn byte_array(self, bytes: &[u8]) -> Self {
        self.varint(bytes.len() as i32).raw(bytes)
    }

    pub fn raw(mut self, bytes: &[u8]) -> Self {
        self.data.extend(bytes);

        self
    }

    pub fn position(self, pos: BlockPos) -> Self {
        let x = (pos.x as i64 & 0x3ff_ffff) << 38;
        let y = (pos.y as i64 & 0xfff) << 26;
        let z = pos.z as i64 & 0x3ff_ffff;

        self.i64(x | y | z)
    }

    pub fn slot(self, slot: &Slot) -> Self {
        let Some(stack) = slot else {
            return self.i16(-1);
        };

        let mut writer = self.i16(stack.id).u8(stack.count).i16(stack.damage);
        if !wire().tags_item(stack.id) {
            return writer;
        }

        wire().write_tag(&mut writer.data, stack.tag.as_deref());

        writer
    }

    pub fn nbt(mut self, root: &nbt::Compound) -> Self {
        wire().write_tag(&mut self.data, Some(root));

        self
    }

    pub fn each<T>(self, items: impl IntoIterator<Item = T>, write: impl Fn(Self, T) -> Self) -> Self {
        items.into_iter().fold(self, write)
    }

    pub fn finish(self) -> Bytes {
        self.data.into()
    }
}

pub fn push_varint(out: &mut Vec<u8>, value: i32) {
    let mut rest = value as u32;
    while rest >= 0x80 {
        out.push(rest as u8 | 0x80);
        rest >>= 7;
    }

    out.push(rest as u8);
}

pub fn push_wide(out: &mut Vec<u8>, text: &str) {
    let units: Vec<u16> = text.encode_utf16().collect();
    out.extend((units.len() as i16).to_be_bytes());
    out.extend(units.iter().flat_map(|unit| unit.to_be_bytes()));
}

pub fn old_kick(reason: &str) -> Bytes {
    const KICK: u8 = 0xff;

    let mut ret = vec![KICK];
    push_wide(&mut ret, reason);

    ret.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_keep_their_sign() {
        for pos in [(0, 0, 0), (-1, 255, -1), (29_999_999, 64, -30_000_000), (-512, 0, 77)] {
            let pos = BlockPos::new(pos.0, pos.1, pos.2);
            let packet = PacketWriter::new(0).position(pos).finish();

            assert_eq!(PacketReader::new(&packet[1..]).position().unwrap(), pos);
        }
    }

    #[test]
    fn varints_round_trip() {
        for value in [0, 1, 127, 128, 25565, i32::MAX, -1, i32::MIN] {
            let mut out = Vec::new();
            push_varint(&mut out, value);

            assert_eq!(PacketReader::new(&out).varint().unwrap(), value);
        }
    }

    #[test]
    fn oversized_varints_are_rejected() {
        assert!(PacketReader::new(&[0xff; 6]).varint().is_err());
    }
}
