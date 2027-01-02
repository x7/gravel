use bytes::Bytes;

use super::incoming;
use crate::game::block_entity::BlockEntity;
use crate::item::{ItemStack, Slot};
use crate::nbt::Compound;
use crate::net::codec::{Decoded, PacketWriter};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::version::b1_1::wire::Packets as Newer;
use crate::version::v1_7_10::wire::write_tall;
use crate::world::position::BlockPos;

const POCKETS: i32 = OLD_ID | 0x05;
const HEALTH: i32 = OLD_ID | 0x08;
const HELD: i32 = OLD_ID | 0x10;
const HAND_OVER: i32 = OLD_ID | 0x11;
const BLOCK_DATA: i32 = OLD_ID | 0x3b;

pub struct Packets;

fn pocket(part: i32, items: Vec<Slot>) -> Bytes {
    let writer = PacketWriter::new(POCKETS).i32(part).i16(items.len() as i16);

    writer.each(&items, PacketWriter::slot).finish()
}

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer
    }

    fn split(&self, data: &[u8]) -> Decoded<Option<(usize, usize)>> {
        Ok(incoming::measure(data)?.map(|len| (0, len)))
    }

    fn read(&self, data: &[u8]) -> Decoded<Serverbound> {
        incoming::read(data)
    }

    fn health(&self, health: f32, _food: i32, _saturation: f32) -> Bytes {
        PacketWriter::new(HEALTH).i8(health.ceil() as i8).finish()
    }

    fn animation(&self, entity: i32, animation: u8) -> Bytes {
        if animation != SWING {
            return Bytes::new();
        }

        self.based_on().animation(entity, animation)
    }

    fn equipment(&self, entity: i32, slot: i16, item: &Slot) -> Bytes {
        if slot != 0 {
            return Bytes::new();
        }

        let id = item.as_ref().map_or(0, |stack| stack.id);

        PacketWriter::new(HELD).i32(entity).i16(id).finish()
    }

    fn open_window(&self, _window: u8, _kind: &str, _title: &str, _slots: u8) -> Bytes {
        Bytes::new()
    }

    fn open_horse_window(&self, _window: u8, _title: &str, _slots: u8, _horse: i32) -> Bytes {
        Bytes::new()
    }

    fn close_window(&self, _window: u8) -> Bytes {
        Bytes::new()
    }

    fn set_slot(&self, _window: i8, _slot: i16, _item: &Slot) -> Bytes {
        Bytes::new()
    }

    fn window_items(&self, _window: u8, items: &[Slot]) -> Bytes {
        let worn = items[5..9].iter().rev().cloned().collect();
        let spare = [None];
        let carried = [&items[36..45], &items[9..36], &spare].concat();

        [pocket(-1, carried), pocket(-2, items[1..5].to_vec()), pocket(-3, worn)].concat().into()
    }

    fn hand_over(&self, stack: &ItemStack) -> Bytes {
        PacketWriter::new(HAND_OVER).i16(stack.id).u8(stack.count).i16(stack.damage).finish()
    }

    fn window_property(&self, _window: u8, _kind: &str, _property: i16, _value: i16) -> Bytes {
        Bytes::new()
    }

    fn confirm_click(&self, _window: u8, _action: i16, _accepted: bool) -> Bytes {
        Bytes::new()
    }

    fn sign(&self, pos: BlockPos, lines: &[String; 4]) -> Bytes {
        self.block_entity(pos, 0, &BlockEntity::Sign(lines.clone()).to_nbt(pos))
    }

    fn block_entity(&self, pos: BlockPos, _action: u8, data: &Compound) -> Bytes {
        write_tall(PacketWriter::new(BLOCK_DATA), pos).nbt(data).finish()
    }
}
