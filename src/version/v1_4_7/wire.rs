use std::collections::BTreeSet;

use bytes::Bytes;

use crate::data::items::FILLED_MAP;
use crate::game::scores::{Objective, Team};
use crate::item::Slot;
use crate::net::codec::PacketWriter;
use crate::net::packets::*;
use crate::version::v1_5_2::wire::Packets as Newer;
use crate::world::position::Vec3;

const CART: u8 = 10;
const DROPPED_ITEM: i32 = 0x115;

pub struct Packets {
    pub turns_objects: bool,
    pub wide_maps: bool,
    pub tags_shown_items: bool,
    pub tags_dropped_items: bool,
}

fn throw(value: f64) -> i8 {
    (value * 128.0) as i8
}

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer
    }

    fn packet_id(&self, id: i32) -> u8 {
        match id {
            DROPPED_ITEM => 0x15,
            _ => self.based_on().packet_id(id),
        }
    }

    fn field(&self, field: Field, value: &Meta) -> Vec<(u8, Meta)> {
        match field {
            Field::Name | Field::NameShown => Vec::new(),
            Field::Stack if !self.turns_objects => Vec::new(),
            Field::Arrows if !self.tags_shown_items => Vec::new(),
            _ => self.based_on().field(field, value),
        }
    }

    fn shown_item(&self, writer: PacketWriter, item: &Slot) -> PacketWriter {
        match item {
            Some(stack) if !self.tags_shown_items => writer.i16(stack.id).u8(stack.count).i16(stack.damage),
            _ => writer.slot(item),
        }
    }

    fn held_slot(&self, slot: usize) -> Bytes {
        match self.turns_objects {
            true => self.based_on().held_slot(slot),
            false => Bytes::new(),
        }
    }

    fn spawn_object(&self, entity: i32, kind: u8, placed: &Placed, data: i32) -> Bytes {
        const TURN: usize = 18;

        let (kind, data) = match kind {
            CART => (CART + data as u8, 0),
            _ => (kind, data),
        };
        let full = self.based_on().spawn_object(entity, kind, placed, data);

        match self.turns_objects {
            true => full,
            false => [&full[..TURN], &full[TURN + 2..]].concat().into(),
        }
    }

    fn spawn_item(&self, entity: i32, placed: &Placed, item: &Slot, metadata: &Metadata) -> Vec<Bytes> {
        if self.turns_objects {
            return self.based_on().spawn_item(entity, placed, item, metadata);
        }

        let writer = PacketWriter::new(DROPPED_ITEM).i32(entity);
        let writer = match self.tags_dropped_items {
            true => writer.slot(item),
            false => self.shown_item(writer, item),
        };
        let writer = write_spot(writer, placed.spot);
        let motion = placed.motion;

        vec![writer.i8(throw(motion.x)).i8(throw(motion.y)).i8(throw(motion.z)).finish()]
    }

    fn particles(&self, _kind: i32, _spot: Vec3, _spread: Vec3, _speed: f32, _count: i32, _extra: &[i32]) -> Bytes {
        Bytes::new()
    }

    fn open_window(&self, window: u8, kind: &str, title: &str, slots: u8) -> Bytes {
        let full = self.based_on().open_window(window, kind, title, slots);

        full.slice(..full.len() - 1)
    }

    fn map_part(&self, id: i16, part: &[u8]) -> Bytes {
        if self.wide_maps {
            return self.based_on().map_part(id, part);
        }

        PacketWriter::new(0x34).i16(FILLED_MAP).i16(id).u8(part.len() as u8).raw(part).finish()
    }

    fn objective(&self, _name: &str, _mode: u8, _objective: &Objective) -> Bytes {
        Bytes::new()
    }

    fn score(&self, _holder: &str, _objective: &str, _value: Option<i32>) -> Bytes {
        Bytes::new()
    }

    fn show_objective(&self, _slot: u8, _name: &str) -> Bytes {
        Bytes::new()
    }

    fn team(&self, _name: &str, _mode: u8, _team: &Team, _members: &BTreeSet<String>) -> Bytes {
        Bytes::new()
    }
}
