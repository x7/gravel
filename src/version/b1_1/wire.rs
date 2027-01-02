use bytes::Bytes;

use super::incoming;
use crate::item::Slot;
use crate::net::Profile;
use crate::net::codec::{Decoded, PacketWriter};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::version::b1_4::wire::Packets as Newer;
use crate::version::v1_2_5::wire::{cut, cut_end};
use crate::version::{StateSignal, rules, wire};
use crate::world::position::BlockPos;

pub struct Packets;

impl Packets {
    fn signals(&self, entity: i32, metadata: &Metadata) -> Vec<(bool, Bytes)> {
        const FUSE: [i8; 2] = [5, 4];

        let signal = |(field, value): &(Field, Meta)| match (field, value) {
            (Field::Flags, Meta::Byte(flags)) => {
                let state = |signal: &StateSignal| {
                    let on = flags & signal.flag != 0;
                    let number = [signal.off, signal.on][on as usize];

                    (on, PacketWriter::new(0x0b).i32(entity).u8(number).finish())
                };

                rules().primal.state_signals.iter().map(state).collect()
            }
            (Field::Fuse, Meta::Byte(fuse)) => vec![(*fuse > 0, wire().status(entity, FUSE[(*fuse > 0) as usize]))],
            _ => Vec::new(),
        };

        metadata.iter().flat_map(signal).collect()
    }

    fn introduce(&self, spawn: Bytes, entity: i32, metadata: &Metadata) -> Bytes {
        let signals = self.signals(entity, metadata).into_iter().filter(|(on, _)| *on).map(|(_, packet)| packet);

        [spawn].into_iter().chain(signals).collect::<Vec<_>>().concat().into()
    }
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

    fn metadata(&self, entity: i32, metadata: &Metadata) -> Bytes {
        let packets = self.signals(entity, metadata).into_iter().map(|(_, packet)| packet);

        packets.collect::<Vec<_>>().concat().into()
    }

    fn equipment(&self, entity: i32, slot: i16, item: &Slot) -> Bytes {
        cut_end(&self.based_on().equipment(entity, slot, item), size_of::<i16>())
    }

    fn spawn_player(&self, entity: i32, profile: &Profile, placed: &Placed, held: i16, metadata: &Metadata) -> Bytes {
        const NO_METADATA: usize = 6;

        let full = self.based_on().spawn_player(entity, profile, placed, held, &Vec::new());

        self.introduce(cut_end(&full, NO_METADATA), entity, metadata)
    }

    fn spawn_mob(&self, entity: i32, kind: u8, placed: &Placed, metadata: &Metadata) -> Bytes {
        let full = self.based_on().spawn_mob(entity, kind, placed, &Vec::new());

        self.introduce(cut_end(&full, 1), entity, metadata)
    }

    fn spawn_item(&self, entity: i32, placed: &Placed, item: &Slot, _metadata: &Metadata) -> Vec<Bytes> {
        const DAMAGE: usize = 8;

        let full = self.based_on().spawn_item(entity, placed, item, &Vec::new());

        vec![cut(&full[0], DAMAGE, size_of::<i16>())]
    }

    fn spawn_painting(&self, _entity: i32, _art: &str, _pos: BlockPos, _facing: u8) -> Bytes {
        Bytes::new()
    }

    fn block_action(&self, _pos: BlockPos, _first: u8, _second: u8, _block: u16) -> Bytes {
        Bytes::new()
    }

    fn set_slot(&self, window: i8, slot: i16, item: &Slot) -> Bytes {
        const DAMAGE: usize = 7;

        let full = self.based_on().set_slot(window, slot, item);
        match item {
            Some(_) => cut(&full, DAMAGE, 1),
            None => full,
        }
    }
}
